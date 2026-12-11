use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::error::AppError;
use crate::storage::crypto::{hash_password, verify_password};
use crate::storage::json_store::{read_json_vec, write_json_atomic};

pub const USERS_FILE: &str = "users.json";
pub const SESSIONS_FILE: &str = "sessions.json";
pub const MIN_PASSWORD_LEN: usize = 6;
pub const MAX_PASSWORD_LEN: usize = 128;
pub const MAX_NAME_LEN: usize = 60;
pub const MAX_EMAIL_LEN: usize = 120;

const ERR_DUPLICATE_EMAIL: &str = "Ya existe una cuenta registrada con ese correo.";
const ERR_INVALID_CREDENTIALS: &str = "Correo o contraseña incorrectos.";
const ERR_INVALID_SESSION: &str = "Tu sesión no es válida o expiró. Inicia sesión de nuevo.";
const ERR_EMPTY_NAME: &str = "El nombre no puede estar vacío.";
const ERR_INVALID_EMAIL: &str = "Ingresa un correo electrónico válido.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthUser {
    pub id: String,
    pub name: String,
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthResponse {
    pub token: String,
    pub user: AuthUser,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterRequest {
    pub name: String,
    pub email: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredUser {
    id: String,
    name: String,
    email: String,
    password_hash: String,
    created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredSession {
    token: String,
    user_id: String,
    created_at: u64,
}

impl From<&StoredUser> for AuthUser {
    fn from(user: &StoredUser) -> Self {
        Self {
            id: user.id.clone(),
            name: user.name.clone(),
            email: user.email.clone(),
        }
    }
}

/// Almacén persistente de usuarios y sesiones autenticadas sobre JSON atómico.
#[derive(Clone)]
pub struct AuthStore {
    users_path: PathBuf,
    sessions_path: PathBuf,
    lock: Arc<RwLock<()>>,
}

impl AuthStore {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            users_path: data_dir.join(USERS_FILE),
            sessions_path: data_dir.join(SESSIONS_FILE),
            lock: Arc::new(RwLock::new(())),
        }
    }

    pub async fn register(&self, req: RegisterRequest) -> Result<AuthResponse, AppError> {
        let name = validate_name(&req.name)?;
        let email = normalize_and_validate_email(&req.email)?;
        validate_password(&req.password)?;

        let _guard = self.lock.write().await;
        let mut users: Vec<StoredUser> = read_json_vec(&self.users_path).await?;
        if users.iter().any(|u| u.email.eq_ignore_ascii_case(&email)) {
            return Err(AppError::bad_request(ERR_DUPLICATE_EMAIL));
        }

        let user = StoredUser {
            id: Uuid::new_v4().to_string(),
            name,
            email,
            password_hash: hash_password(&req.password),
            created_at: now_epoch_secs(),
        };
        users.push(user.clone());
        write_json_atomic(&self.users_path, &users).await?;
        self.append_session(&user).await
    }

    pub async fn login(&self, req: LoginRequest) -> Result<AuthResponse, AppError> {
        let email = req.email.trim().to_lowercase();
        if email.is_empty() || req.password.is_empty() {
            return Err(AppError::unauthorized(ERR_INVALID_CREDENTIALS));
        }

        let _guard = self.lock.write().await;
        let users: Vec<StoredUser> = read_json_vec(&self.users_path).await?;
        let Some(user) = users.iter().find(|u| u.email.eq_ignore_ascii_case(&email)) else {
            return Err(AppError::unauthorized(ERR_INVALID_CREDENTIALS));
        };

        if !verify_password(&req.password, &user.password_hash) {
            return Err(AppError::unauthorized(ERR_INVALID_CREDENTIALS));
        }

        self.append_session(user).await
    }

    async fn append_session(&self, user: &StoredUser) -> Result<AuthResponse, AppError> {
        let session = StoredSession {
            token: Uuid::new_v4().to_string(),
            user_id: user.id.clone(),
            created_at: now_epoch_secs(),
        };
        let mut sessions: Vec<StoredSession> = read_json_vec(&self.sessions_path).await?;
        sessions.push(session.clone());
        write_json_atomic(&self.sessions_path, &sessions).await?;

        Ok(AuthResponse {
            token: session.token,
            user: AuthUser::from(user),
        })
    }

    pub async fn resolve_token(&self, token: &str) -> Result<AuthUser, AppError> {
        let clean_token = token.trim();
        if clean_token.is_empty() {
            return Err(AppError::unauthorized(ERR_INVALID_SESSION));
        }

        let _guard = self.lock.read().await;
        let sessions: Vec<StoredSession> = read_json_vec(&self.sessions_path).await?;
        let Some(session) = sessions.iter().find(|s| s.token == clean_token) else {
            return Err(AppError::unauthorized(ERR_INVALID_SESSION));
        };

        let users: Vec<StoredUser> = read_json_vec(&self.users_path).await?;
        let Some(user) = users.iter().find(|u| u.id == session.user_id) else {
            return Err(AppError::unauthorized(ERR_INVALID_SESSION));
        };

        Ok(AuthUser::from(user))
    }

    pub async fn logout(&self, token: &str) -> Result<(), AppError> {
        let clean_token = token.trim();
        if clean_token.is_empty() {
            return Ok(());
        }

        let _guard = self.lock.write().await;
        let mut sessions: Vec<StoredSession> = read_json_vec(&self.sessions_path).await?;
        let original_len = sessions.len();
        sessions.retain(|s| s.token != clean_token);

        if sessions.len() == original_len {
            return Ok(());
        }

        write_json_atomic(&self.sessions_path, &sessions).await
    }
}

fn validate_name(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::bad_request(ERR_EMPTY_NAME));
    }
    if trimmed.chars().count() > MAX_NAME_LEN {
        return Err(AppError::bad_request(format!(
            "El nombre no puede exceder {MAX_NAME_LEN} caracteres."
        )));
    }
    Ok(trimmed.to_string())
}

fn normalize_and_validate_email(raw: &str) -> Result<String, AppError> {
    let email = raw.trim().to_lowercase();
    if email.is_empty() || email.chars().any(char::is_whitespace) {
        return Err(AppError::bad_request(ERR_INVALID_EMAIL));
    }
    if email.chars().count() > MAX_EMAIL_LEN {
        return Err(AppError::bad_request(format!(
            "El correo no puede exceder {MAX_EMAIL_LEN} caracteres."
        )));
    }

    let Some((local, domain)) = email.split_once('@') else {
        return Err(AppError::bad_request(ERR_INVALID_EMAIL));
    };
    let valid_domain =
        !domain.is_empty() && !domain.contains('@') && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.');
    if local.is_empty() || !valid_domain {
        return Err(AppError::bad_request(ERR_INVALID_EMAIL));
    }

    Ok(email)
}

fn validate_password(password: &str) -> Result<(), AppError> {
    let len = password.chars().count();
    if !(MIN_PASSWORD_LEN..=MAX_PASSWORD_LEN).contains(&len) {
        return Err(AppError::bad_request(format!(
            "La contraseña debe tener entre {MIN_PASSWORD_LEN} y {MAX_PASSWORD_LEN} caracteres."
        )));
    }
    Ok(())
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_store() -> (PathBuf, AuthStore) {
        let dir = std::env::temp_dir().join(format!("wybie_auth_test_{}", Uuid::new_v4()));
        let store = AuthStore::new(&dir);
        (dir, store)
    }

    #[tokio::test]
    async fn register_and_resolve_token_succeed() {
        let (dir, store) = create_test_store();
        let res = store
            .register(RegisterRequest {
                name: "  Ana Pérez  ".to_string(),
                email: "  Ana@Example.COM ".to_string(),
                password: "secreto123".to_string(),
            })
            .await
            .unwrap();

        assert_eq!(res.user.name, "Ana Pérez");
        assert_eq!(res.user.email, "ana@example.com");
        assert!(!res.token.is_empty());

        let resolved = store.resolve_token(&res.token).await.unwrap();
        assert_eq!(resolved, res.user);

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn register_rejects_duplicate_email_case_insensitive() {
        let (dir, store) = create_test_store();
        store
            .register(RegisterRequest {
                name: "Luis".to_string(),
                email: "luis@wybie.app".to_string(),
                password: "clave123".to_string(),
            })
            .await
            .unwrap();

        let dup = store
            .register(RegisterRequest {
                name: "Luis Otro".to_string(),
                email: "  LUIS@WYBIE.APP ".to_string(),
                password: "clave456".to_string(),
            })
            .await;

        assert!(matches!(dup, Err(AppError::BadRequest(_))));
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn login_valid_and_invalid_password() {
        let (dir, store) = create_test_store();
        store
            .register(RegisterRequest {
                name: "Sofía".to_string(),
                email: "sofia@wybie.app".to_string(),
                password: "mi-password".to_string(),
            })
            .await
            .unwrap();

        let ok = store
            .login(LoginRequest {
                email: " SOFIA@wybie.app ".to_string(),
                password: "mi-password".to_string(),
            })
            .await
            .unwrap();
        assert_eq!(store.resolve_token(&ok.token).await.unwrap(), ok.user);

        let wrong = store
            .login(LoginRequest {
                email: "sofia@wybie.app".to_string(),
                password: "incorrecta".to_string(),
            })
            .await;
        assert!(matches!(wrong, Err(AppError::Unauthorized(_))));

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn logout_invalidates_token() {
        let (dir, store) = create_test_store();
        let res = store
            .register(RegisterRequest {
                name: "Marco".to_string(),
                email: "marco@wybie.app".to_string(),
                password: "password123".to_string(),
            })
            .await
            .unwrap();

        store.logout(&res.token).await.unwrap();
        let resolved = store.resolve_token(&res.token).await;
        assert!(matches!(resolved, Err(AppError::Unauthorized(_))));

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
