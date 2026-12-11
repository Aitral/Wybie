use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use crate::agents::tool_to_app_error;
use crate::api::AppState;
use crate::config::AppConfig;
use crate::error::AppError;
use crate::models::garment::Garment;
use crate::models::outfit::{OutfitProposal, OutfitRequest};
use crate::storage::files::validate_image;
use crate::storage::json_store::JsonStore;

const UPLOADS_URL_PREFIX: &str = "/uploads/";
const UPLOADS_DIR: &str = "uploads";

const STEP_ANALYZING_CLOSET: &str = "Analizando tu clóset y ocasión...";
const STEP_BUILDING_LOOKBOOK: &str = "Armando lookbook editorial...";
pub(crate) const STEP_LOOKBOOK_READY: &str = "Lookbook listo.";

const PROGRESS_ANALYZING: u8 = 40;
const PROGRESS_BUILDING: u8 = 85;

const ERR_INVALID_REFERENCE: &str = "La URL de imagen de referencia es inválida.";
const ERR_REFERENCE_NOT_FOUND: &str = "No se encontró la imagen de referencia seleccionada.";
const ERR_REFERENCE_READ: &str = "No se pudo leer la imagen de referencia.";
const ERR_NO_VALID_OUTFITS: &str = "No se pudieron armar outfits válidos con las prendas de tu clóset.";
const ERR_SERIALIZE_OUTFITS: &str = "No se pudo preparar el resultado de los outfits.";

/// Genera propuestas de outfits usando `StylistLlm`, sanitiza IDs reales y persiste en disco.
pub async fn run_stylist(
    state: AppState, store: JsonStore, job_id: String, request: OutfitRequest, closet: Vec<Garment>,
) {
    let result = process_stylist(&state, &store, &job_id, request, closet).await;
    complete_or_fail_outfits(&state, &job_id, result).await;
}

/// Filtra IDs inexistentes o duplicados en `closet` y descarta propuestas vacías.
pub(crate) fn sanitize_outfits(proposals: Vec<OutfitProposal>, closet: &[Garment]) -> Vec<OutfitProposal> {
    let valid_ids: HashSet<&str> = closet.iter().map(|g| g.id.as_str()).collect();
    proposals
        .into_iter()
        .filter_map(|mut proposal| {
            let mut seen = HashSet::new();
            proposal.garment_ids.retain(|id| valid_ids.contains(id.as_str()) && seen.insert(id.clone()));
            (!proposal.garment_ids.is_empty()).then_some(proposal)
        })
        .collect()
}

async fn process_stylist(
    state: &AppState, store: &JsonStore, job_id: &str, request: OutfitRequest, closet: Vec<Garment>,
) -> Result<Vec<OutfitProposal>, AppError> {
    state.jobs.set_processing(job_id, STEP_ANALYZING_CLOSET, PROGRESS_ANALYZING).await;
    let reference_bytes = load_reference_bytes(&state.config, request.reference_image_url.as_deref()).await?;

    let raw_proposals = state
        .agents
        .stylist_llm
        .generate_outfits(closet.clone(), request, reference_bytes)
        .await
        .map_err(tool_to_app_error)?;

    let proposals = sanitize_outfits(raw_proposals, &closet);
    if proposals.is_empty() {
        return Err(AppError::internal(ERR_NO_VALID_OUTFITS, "sanitize_outfits devolvió lista vacía"));
    }

    state.jobs.set_processing(job_id, STEP_BUILDING_LOOKBOOK, PROGRESS_BUILDING).await;
    store.add_outfits(proposals).await
}

async fn load_reference_bytes(
    config: &AppConfig, reference_url: Option<&str>,
) -> Result<Option<(Vec<u8>, String)>, AppError> {
    let Some(raw) = reference_url.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let Some(rel_subpath) = raw.strip_prefix(UPLOADS_URL_PREFIX) else {
        return Ok(None);
    };
    let path = resolve_safe_upload_path(&config.data_dir, rel_subpath)?;
    read_and_validate_reference(config, &path).await
}

fn resolve_safe_upload_path(data_dir: &Path, rel_subpath: &str) -> Result<PathBuf, AppError> {
    if rel_subpath.is_empty() || rel_subpath.contains("..") || rel_subpath.contains('\\') {
        return Err(AppError::bad_request(ERR_INVALID_REFERENCE));
    }
    let rel_path = Path::new(rel_subpath);
    let all_normal = rel_path.components().all(|c| matches!(c, Component::Normal(_)));
    if !all_normal {
        return Err(AppError::bad_request(ERR_INVALID_REFERENCE));
    }
    Ok(data_dir.join(UPLOADS_DIR).join(rel_path))
}

async fn read_and_validate_reference(
    config: &AppConfig, path: &Path,
) -> Result<Option<(Vec<u8>, String)>, AppError> {
    let bytes = match tokio::fs::read(path).await {
        Ok(data) => data,
        Err(err) if err.kind() == ErrorKind::NotFound && config.mock_mode => {
            tracing::warn!(path = %path.display(), "Referencia no encontrada en MOCK_MODE");
            return Ok(None);
        }
        Err(err) if err.kind() == ErrorKind::NotFound => {
            return Err(AppError::bad_request(ERR_REFERENCE_NOT_FOUND));
        }
        Err(err) => return Err(AppError::internal(ERR_REFERENCE_READ, err.to_string())),
    };
    let format = validate_image(&bytes, config.max_upload_bytes)?;
    Ok(Some((bytes, format.mime_type().to_string())))
}

async fn complete_or_fail_outfits(
    state: &AppState, job_id: &str, result: Result<Vec<OutfitProposal>, AppError>,
) {
    let serialized = result.and_then(|outfits| {
        serde_json::to_value(&outfits).map_err(|e| AppError::internal(ERR_SERIALIZE_OUTFITS, e.to_string()))
    });
    match serialized {
        Ok(value) => state.jobs.complete(job_id, STEP_LOOKBOOK_READY, value).await,
        Err(err) => {
            if let AppError::Internal { ref internal_detail, .. } = err {
                tracing::error!(job_id = %job_id, detail = %internal_detail, "Error en agente stylist");
            }
            state.jobs.fail(job_id, err.to_string()).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::garment::{GarmentCategory, Season};

    fn garment(id: &str) -> Garment {
        Garment {
            id: id.to_string(),
            name: format!("Prenda {id}"),
            image_url: format!("/uploads/clean/{id}.png"),
            original_url: format!("/uploads/raw/{id}.jpg"),
            category: GarmentCategory::Top,
            colors: vec!["negro".to_string()],
            style_tags: vec!["minimalista".to_string()],
            seasons: vec![Season::Otono],
        }
    }

    fn proposal(id: &str, garment_ids: Vec<&str>) -> OutfitProposal {
        OutfitProposal {
            id: id.to_string(),
            title: format!("Look {id}"),
            garment_ids: garment_ids.into_iter().map(String::from).collect(),
            editorial_note: "Nota editorial".to_string(),
            palette: vec!["#FFFFFF".to_string(), "#0A0A0A".to_string()],
            missing_piece_query: None,
        }
    }

    #[test]
    fn sanitize_outfits_removes_unknown_duplicates_and_empty_proposals() {
        let closet = vec![garment("g1"), garment("g2"), garment("g3")];
        let raw = vec![
            proposal("o1", vec!["fake-1", "fake-2"]),
            proposal("o2", vec!["g1", "fake-9", "g1", "g3", "g3"]),
            proposal("o3", vec![]),
        ];

        let sanitized = sanitize_outfits(raw, &closet);
        assert_eq!(sanitized.len(), 1);
        assert_eq!(sanitized[0].id, "o2");
        assert_eq!(sanitized[0].garment_ids, vec!["g1", "g3"]);
    }

    #[test]
    fn resolve_safe_upload_path_blocks_traversal() {
        let base = Path::new("/tmp/wybie");
        assert!(resolve_safe_upload_path(base, "../secrets.txt").is_err());
        assert!(resolve_safe_upload_path(base, "raw/../../etc/passwd").is_err());
        assert!(resolve_safe_upload_path(base, "raw\\ref.png").is_err());
        assert!(resolve_safe_upload_path(base, "").is_err());

        let valid = resolve_safe_upload_path(base, "raw/ref-1.png").unwrap();
        assert_eq!(valid, base.join("uploads").join("raw/ref-1.png"));
    }
}
