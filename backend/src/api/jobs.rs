use axum::extract::{Path, State};
use axum::Json;

use crate::api::AppState;
use crate::error::AppError;
use crate::models::job::JobState;

const INVALID_JOB_ID_MSG: &str = "El identificador del trabajo es inválido.";

/// Consulta el estado actual de un trabajo asíncrono por su identificador.
pub async fn get_job(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<JobState>, AppError> {
    let trimmed_id = id.trim();
    if trimmed_id.is_empty() {
        return Err(AppError::bad_request(INVALID_JOB_ID_MSG));
    }

    let job = state.jobs.get_job(trimmed_id).await?;
    Ok(Json(job))
}
