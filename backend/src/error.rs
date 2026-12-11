use std::fmt;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;

use crate::models::job::ApiErrorResponse;

/// Error controlado de la aplicación que oculta detalles internos al cliente.
#[derive(Debug)]
pub enum AppError {
    BadRequest(String),
    NotFound(String),
    Unauthorized(String),
    Internal {
        user_message: String,
        internal_detail: String,
    },
}

impl AppError {
    /// Construye un error de validación o petición inválida (`400 Bad Request`).
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self::BadRequest(msg.into())
    }

    /// Construye un error de recurso inexistente (`404 Not Found`).
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::NotFound(msg.into())
    }

    /// Construye un error de autenticación o sesión inválida (`401 Unauthorized`).
    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self::Unauthorized(msg.into())
    }

    /// Construye un error interno (`500`) separando el mensaje seguro del detalle de log.
    pub fn internal(user_msg: impl Into<String>, detail: impl Into<String>) -> Self {
        Self::Internal {
            user_message: user_msg.into(),
            internal_detail: detail.into(),
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadRequest(msg) | Self::NotFound(msg) | Self::Unauthorized(msg) => {
                f.write_str(msg)
            }
            Self::Internal { user_message, .. } => f.write_str(user_message),
        }
    }
}

impl std::error::Error for AppError {}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, error) = match self {
            Self::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg),
            Self::NotFound(msg) => (StatusCode::NOT_FOUND, msg),
            Self::Unauthorized(msg) => (StatusCode::UNAUTHORIZED, msg),
            Self::Internal {
                user_message,
                internal_detail,
            } => {
                tracing::error!(detail = %internal_detail, "Error interno del servidor");
                (StatusCode::INTERNAL_SERVER_ERROR, user_message)
            }
        };

        (status, Json(ApiErrorResponse { error })).into_response()
    }
}
