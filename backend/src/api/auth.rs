use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::Json;

use crate::api::AppState;
use crate::error::AppError;
use crate::storage::auth_store::{AuthResponse, AuthUser, LoginRequest, RegisterRequest};
use crate::storage::json_store::JsonStore;

const BEARER_SCHEME: &str = "Bearer";
const ERR_INVALID_AUTH_HEADER: &str = "Encabezado de autorización inválido.";
const ERR_LOGIN_REQUIRED: &str = "Inicia sesión para continuar.";

/// Extrae el token Bearer del encabezado `Authorization` si está presente.
pub fn extract_bearer_token(headers: &HeaderMap) -> Result<Option<String>, AppError> {
    let Some(raw_header) = headers.get(header::AUTHORIZATION) else {
        return Ok(None);
    };

    let Ok(header_str) = raw_header.to_str() else {
        return Err(AppError::unauthorized(ERR_INVALID_AUTH_HEADER));
    };

    let Some((scheme, rest)) = header_str.trim().split_once(' ') else {
        return Err(AppError::unauthorized(ERR_INVALID_AUTH_HEADER));
    };

    if !scheme.eq_ignore_ascii_case(BEARER_SCHEME) {
        return Err(AppError::unauthorized(ERR_INVALID_AUTH_HEADER));
    }

    let token = rest.trim();
    if token.is_empty() {
        return Err(AppError::unauthorized(ERR_INVALID_AUTH_HEADER));
    }

    Ok(Some(token.to_string()))
}

/// Resuelve el almacén de clóset correspondiente al usuario autenticado o al clóset por defecto.
pub async fn resolve_request_store(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<JsonStore, AppError> {
    let Some(token) = extract_bearer_token(headers)? else {
        return Ok(state.store.clone());
    };

    let user = state.auth.resolve_token(&token).await?;
    Ok(state.store.for_user(&user.id))
}

/// Registra una nueva cuenta de usuario y devuelve su sesión inicial.
pub async fn register(
    State(state): State<AppState>,
    Json(payload): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<AuthResponse>), AppError> {
    let res = state.auth.register(payload).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

/// Inicia sesión con correo y contraseña y devuelve un nuevo token de sesión.
pub async fn login(
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, AppError> {
    let res = state.auth.login(payload).await?;
    Ok(Json(res))
}

/// Devuelve el perfil del usuario autenticado por token Bearer.
pub async fn me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<AuthUser>, AppError> {
    let token = require_bearer_token(&headers)?;
    let user = state.auth.resolve_token(&token).await?;
    Ok(Json(user))
}

/// Revoca la sesión asociada al token Bearer actual.
pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<StatusCode, AppError> {
    let token = require_bearer_token(&headers)?;
    state.auth.logout(&token).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn require_bearer_token(headers: &HeaderMap) -> Result<String, AppError> {
    extract_bearer_token(headers)?.ok_or_else(|| AppError::unauthorized(ERR_LOGIN_REQUIRED))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn extract_bearer_token_handles_missing_valid_and_invalid_headers() {
        let empty = HeaderMap::new();
        assert_eq!(extract_bearer_token(&empty).unwrap(), None);

        let mut valid = HeaderMap::new();
        valid.insert(header::AUTHORIZATION, HeaderValue::from_static("Bearer tok-123"));
        assert_eq!(
            extract_bearer_token(&valid).unwrap(),
            Some("tok-123".to_string())
        );

        let mut lowercase = HeaderMap::new();
        lowercase.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("bearer   tok-456  "),
        );
        assert_eq!(
            extract_bearer_token(&lowercase).unwrap(),
            Some("tok-456".to_string())
        );

        for invalid in ["Basic abc", "Bearer", "Bearer   ", "tok-sin-esquema"] {
            let mut headers = HeaderMap::new();
            headers.insert(header::AUTHORIZATION, HeaderValue::from_static(invalid));
            assert!(matches!(
                extract_bearer_token(&headers),
                Err(AppError::Unauthorized(_))
            ));
        }
    }
}
