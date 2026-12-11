use std::collections::HashMap;
use std::sync::Arc;

use serde_json::Value;
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::error::AppError;
use crate::models::job::{JobState, JobStatus};

/// Progreso inicial de un trabajo recién encolado.
pub const PROGRESS_QUEUED: u8 = 0;

/// Progreso final de un trabajo completado.
pub const PROGRESS_COMPLETED: u8 = 100;

const JOB_NOT_FOUND_MSG: &str = "Trabajo no encontrado.";

/// Gestor en memoria del estado y progreso de los trabajos asíncronos.
#[derive(Clone, Default)]
pub struct JobManager {
    jobs: Arc<RwLock<HashMap<String, JobState>>>,
}

impl JobManager {
    /// Crea una nueva instancia vacía de `JobManager`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registra un trabajo nuevo en estado `Queued` y devuelve su identificador único.
    pub async fn create_job(&self, initial_step: impl Into<String>) -> String {
        let id = Uuid::new_v4().to_string();
        let state = JobState {
            id: id.clone(),
            status: JobStatus::Queued,
            step: initial_step.into(),
            progress: PROGRESS_QUEUED,
            result: None,
            error: None,
        };

        let mut jobs = self.jobs.write().await;
        jobs.insert(id.clone(), state);
        id
    }

    /// Obtiene una copia del estado actual de un trabajo por su identificador.
    pub async fn get_job(&self, id: &str) -> Result<JobState, AppError> {
        let jobs = self.jobs.read().await;
        jobs.get(id)
            .cloned()
            .ok_or_else(|| AppError::not_found(JOB_NOT_FOUND_MSG))
    }

    /// Marca un trabajo como en procesamiento actualizando su paso y porcentaje.
    pub async fn set_processing(&self, id: &str, step: impl Into<String>, progress: u8) {
        let step = step.into();
        self.update_job(id, |job| {
            job.status = JobStatus::Processing;
            job.step = step;
            job.progress = progress.min(PROGRESS_COMPLETED);
        })
        .await;
    }

    /// Marca un trabajo como completado con su resultado final y progreso al 100 %.
    pub async fn complete(&self, id: &str, step: impl Into<String>, result: Value) {
        let step = step.into();
        self.update_job(id, |job| {
            job.status = JobStatus::Completed;
            job.step = step;
            job.progress = PROGRESS_COMPLETED;
            job.result = Some(result);
            job.error = None;
        })
        .await;
    }

    /// Marca un trabajo como fallido registrando un mensaje seguro para el usuario.
    pub async fn fail(&self, id: &str, user_error: impl Into<String>) {
        let error_msg = user_error.into();
        self.update_job(id, |job| {
            job.status = JobStatus::Failed;
            job.error = Some(error_msg);
            job.result = None;
        })
        .await;
    }

    async fn update_job(&self, id: &str, update: impl FnOnce(&mut JobState)) {
        let mut jobs = self.jobs.write().await;
        let Some(job) = jobs.get_mut(id) else {
            tracing::warn!(job_id = %id, "Intento de actualizar un trabajo inexistente");
            return;
        };
        update(job);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const PROGRESS_HALF: u8 = 50;
    const PROGRESS_OVERFLOW: u8 = 150;

    #[tokio::test]
    async fn complete_lifecycle_updates_state_and_clamps_progress() {
        let manager = JobManager::new();
        let job_id = manager.create_job("En cola").await;

        let queued = manager.get_job(&job_id).await.expect("debe existir el job");
        assert_eq!(queued.id, job_id);
        assert_eq!(queued.status, JobStatus::Queued);
        assert_eq!(queued.step, "En cola");
        assert_eq!(queued.progress, PROGRESS_QUEUED);
        assert!(queued.result.is_none());
        assert!(queued.error.is_none());

        manager
            .set_processing(&job_id, "Procesando prenda", PROGRESS_HALF)
            .await;
        let processing = manager.get_job(&job_id).await.expect("debe existir el job");
        assert_eq!(processing.status, JobStatus::Processing);
        assert_eq!(processing.step, "Procesando prenda");
        assert_eq!(processing.progress, PROGRESS_HALF);

        manager
            .set_processing(&job_id, "Finalizando", PROGRESS_OVERFLOW)
            .await;
        let clamped = manager.get_job(&job_id).await.expect("debe existir el job");
        assert_eq!(clamped.progress, PROGRESS_COMPLETED);

        let payload = json!({ "ok": true });
        manager
            .complete(&job_id, "Completado", payload.clone())
            .await;
        let completed = manager.get_job(&job_id).await.expect("debe existir el job");
        assert_eq!(completed.status, JobStatus::Completed);
        assert_eq!(completed.step, "Completado");
        assert_eq!(completed.progress, PROGRESS_COMPLETED);
        assert_eq!(completed.result, Some(payload));
        assert!(completed.error.is_none());
    }

    #[tokio::test]
    async fn fail_sets_failed_status_and_clears_result() {
        let manager = JobManager::new();
        let job_id = manager.create_job("Inicio").await;
        manager
            .complete(&job_id, "Previo", json!({ "dato": 1 }))
            .await;

        manager.fail(&job_id, "No se pudo procesar la imagen.").await;
        let failed = manager.get_job(&job_id).await.expect("debe existir el job");
        assert_eq!(failed.status, JobStatus::Failed);
        assert_eq!(failed.error.as_deref(), Some("No se pudo procesar la imagen."));
        assert!(failed.result.is_none());
    }

    #[tokio::test]
    async fn get_job_returns_not_found_for_missing_id() {
        let manager = JobManager::new();
        let result = manager.get_job("id-inexistente").await;

        match result {
            Err(AppError::NotFound(msg)) => assert_eq!(msg, JOB_NOT_FOUND_MSG),
            other => panic!("se esperaba AppError::NotFound, se obtuvo: {other:?}"),
        }
    }
}
