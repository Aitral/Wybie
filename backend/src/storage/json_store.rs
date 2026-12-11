use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde::Serialize;
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::error::AppError;
use crate::models::garment::Garment;
use crate::models::outfit::OutfitProposal;

pub const CLOSET_FILE: &str = "closet.json";
pub const OUTFITS_FILE: &str = "outfits.json";
pub const MAX_GARMENT_NAME_LEN: usize = 80;

#[derive(Clone)]
pub struct JsonStore {
    closet_path: PathBuf,
    outfits_path: PathBuf,
    lock: Arc<RwLock<()>>,
}

impl JsonStore {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            closet_path: data_dir.join(CLOSET_FILE),
            outfits_path: data_dir.join(OUTFITS_FILE),
            lock: Arc::new(RwLock::new(())),
        }
    }

    /// Crea un almacén aislado para un usuario bajo `<data_dir>/users/<user_id>`.
    pub fn for_user(&self, user_id: &str) -> Self {
        let base_dir = self.closet_path.parent().unwrap_or_else(|| Path::new("."));
        let safe_id = sanitize_user_id(user_id);
        Self::new(&base_dir.join("users").join(safe_id))
    }

    pub async fn list_garments(&self) -> Result<Vec<Garment>, AppError> {
        let _guard = self.lock.read().await;
        read_json_vec(&self.closet_path).await
    }

    pub async fn add_garment(&self, garment: Garment) -> Result<Garment, AppError> {
        let _guard = self.lock.write().await;
        let mut garments: Vec<Garment> = read_json_vec(&self.closet_path).await?;
        garments.push(garment.clone());
        write_json_atomic(&self.closet_path, &garments).await?;
        Ok(garment)
    }

    pub async fn update_garment_name(
        &self,
        id: &str,
        raw_name: &str,
    ) -> Result<Garment, AppError> {
        let clean_name = validate_garment_name(raw_name)?;
        let _guard = self.lock.write().await;
        let mut garments: Vec<Garment> = read_json_vec(&self.closet_path).await?;

        let Some(garment) = garments.iter_mut().find(|item| item.id == id) else {
            return Err(AppError::not_found("Prenda no encontrada."));
        };

        garment.name = clean_name;
        let updated = garment.clone();
        write_json_atomic(&self.closet_path, &garments).await?;
        Ok(updated)
    }

    pub async fn delete_garment(&self, id: &str) -> Result<(), AppError> {
        let _guard = self.lock.write().await;
        let mut garments: Vec<Garment> = read_json_vec(&self.closet_path).await?;
        let original_len = garments.len();
        garments.retain(|item| item.id != id);

        if garments.len() == original_len {
            return Err(AppError::not_found("Prenda no encontrada."));
        }

        write_json_atomic(&self.closet_path, &garments).await
    }

    pub async fn list_outfits(&self) -> Result<Vec<OutfitProposal>, AppError> {
        let _guard = self.lock.read().await;
        read_json_vec(&self.outfits_path).await
    }

    pub async fn add_outfits(
        &self,
        new_outfits: Vec<OutfitProposal>,
    ) -> Result<Vec<OutfitProposal>, AppError> {
        let _guard = self.lock.write().await;
        let mut outfits: Vec<OutfitProposal> = read_json_vec(&self.outfits_path).await?;
        outfits.extend(new_outfits.clone());
        write_json_atomic(&self.outfits_path, &outfits).await?;
        Ok(new_outfits)
    }
}

fn sanitize_user_id(user_id: &str) -> String {
    let cleaned: String = user_id
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_')
        .collect();
    if cleaned.is_empty() {
        "_invalid_user".to_string()
    } else {
        cleaned
    }
}

fn validate_garment_name(raw_name: &str) -> Result<String, AppError> {
    let trimmed = raw_name.trim();
    if trimmed.is_empty() {
        return Err(AppError::bad_request(
            "El nombre de la prenda no puede estar vacío.",
        ));
    }

    if trimmed.chars().count() > MAX_GARMENT_NAME_LEN {
        let msg = format!(
            "El nombre de la prenda no puede exceder {MAX_GARMENT_NAME_LEN} caracteres."
        );
        return Err(AppError::bad_request(msg.as_str()));
    }

    Ok(trimmed.to_string())
}

pub(crate) async fn read_json_vec<T: DeserializeOwned>(path: &Path) -> Result<Vec<T>, AppError> {
    let bytes = match tokio::fs::read(path).await {
        Ok(content) => content,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => {
            return Err(AppError::internal(
                "No se pudo leer el almacenamiento de datos.",
                err.to_string(),
            ));
        }
    };

    serde_json::from_slice(&bytes).map_err(|err| {
        AppError::internal(
            "El archivo de datos tiene un formato inválido.",
            err.to_string(),
        )
    })
}

pub(crate) async fn write_json_atomic<T: Serialize>(path: &Path, items: &[T]) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|err| {
            AppError::internal(
                "No se pudo preparar la carpeta de datos.",
                err.to_string(),
            )
        })?;
    }

    let payload = serde_json::to_vec_pretty(items).map_err(|err| {
        AppError::internal("No se pudo serializar los datos.", err.to_string())
    })?;

    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("store.json");
    let temp_path = path.with_file_name(format!("{file_name}.tmp.{}", Uuid::new_v4()));

    tokio::fs::write(&temp_path, &payload).await.map_err(|err| {
        AppError::internal("No se pudo escribir el archivo temporal.", err.to_string())
    })?;

    replace_file(&temp_path, path).await
}

async fn replace_file(temp_path: &Path, target_path: &Path) -> Result<(), AppError> {
    if tokio::fs::rename(temp_path, target_path).await.is_ok() {
        return Ok(());
    }

    // En Windows, rename falla si el destino ya existe; eliminamos antes de reintentar.
    if target_path.exists() {
        let _ = tokio::fs::remove_file(target_path).await;
    }

    if let Err(err) = tokio::fs::rename(temp_path, target_path).await {
        let _ = tokio::fs::remove_file(temp_path).await;
        return Err(AppError::internal(
            "No se pudo actualizar el archivo de datos.",
            err.to_string(),
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::garment::{GarmentCategory, Season};

    fn create_test_store() -> (PathBuf, JsonStore) {
        let dir = std::env::temp_dir().join(format!("wybie_store_test_{}", Uuid::new_v4()));
        let store = JsonStore::new(&dir);
        (dir, store)
    }

    fn sample_garment(id: &str, name: &str) -> Garment {
        Garment {
            id: id.to_string(),
            name: name.to_string(),
            image_url: format!("/uploads/clean/{id}.png"),
            original_url: format!("/uploads/raw/{id}.jpg"),
            category: GarmentCategory::Top,
            colors: vec!["blanco".to_string()],
            style_tags: vec!["casual".to_string()],
            seasons: vec![Season::Primavera],
        }
    }

    fn sample_outfit(id: &str, title: &str) -> OutfitProposal {
        OutfitProposal {
            id: id.to_string(),
            title: title.to_string(),
            garment_ids: vec!["g-1".to_string()],
            editorial_note: "Look minimalista de día.".to_string(),
            palette: vec!["#FFFFFF".to_string(), "#111111".to_string()],
            missing_piece_query: None,
        }
    }

    #[tokio::test]
    async fn list_garments_returns_empty_when_file_missing() {
        let (dir, store) = create_test_store();
        let garments = store.list_garments().await.unwrap();
        assert!(garments.is_empty());
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn add_and_list_garments() {
        let (dir, store) = create_test_store();
        let garment = sample_garment("g-1", "Camisa blanca");

        let saved = store.add_garment(garment).await.unwrap();
        let listed = store.list_garments().await.unwrap();

        assert_eq!(saved.id, "g-1");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Camisa blanca");
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn update_garment_name_validates_and_updates() {
        let (dir, store) = create_test_store();
        store
            .add_garment(sample_garment("g-1", "Camisa"))
            .await
            .unwrap();

        let updated = store
            .update_garment_name("g-1", "  Camisa lino beige  ")
            .await
            .unwrap();
        assert_eq!(updated.name, "Camisa lino beige");

        assert!(store.update_garment_name("g-1", "   ").await.is_err());

        let too_long = "a".repeat(MAX_GARMENT_NAME_LEN + 1);
        assert!(store.update_garment_name("g-1", &too_long).await.is_err());
        assert!(store.update_garment_name("missing", "Nuevo").await.is_err());

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn delete_garment_removes_existing_and_rejects_missing() {
        let (dir, store) = create_test_store();
        store
            .add_garment(sample_garment("g-1", "Camisa"))
            .await
            .unwrap();

        store.delete_garment("g-1").await.unwrap();
        assert!(store.list_garments().await.unwrap().is_empty());
        assert!(store.delete_garment("g-1").await.is_err());

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn add_and_list_outfits() {
        let (dir, store) = create_test_store();
        assert!(store.list_outfits().await.unwrap().is_empty());

        let batch = vec![
            sample_outfit("o-1", "Editorial urbano"),
            sample_outfit("o-2", "Minimalista oficina"),
        ];
        let added = store.add_outfits(batch).await.unwrap();
        let listed = store.list_outfits().await.unwrap();

        assert_eq!(added.len(), 2);
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[1].title, "Minimalista oficina");
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn for_user_isolates_closets_and_outfits() {
        let (dir, store) = create_test_store();
        let store_a = store.for_user("user-a");
        let store_b = store.for_user("user-b");

        store_a
            .add_garment(sample_garment("ga-1", "Chaqueta A"))
            .await
            .unwrap();
        store_a
            .add_outfits(vec![sample_outfit("oa-1", "Look A")])
            .await
            .unwrap();

        store_b
            .add_garment(sample_garment("gb-1", "Pantalón B"))
            .await
            .unwrap();
        store_b
            .add_outfits(vec![sample_outfit("ob-1", "Look B")])
            .await
            .unwrap();

        let garments_a = store_a.list_garments().await.unwrap();
        let garments_b = store_b.list_garments().await.unwrap();
        let outfits_a = store_a.list_outfits().await.unwrap();
        let outfits_b = store_b.list_outfits().await.unwrap();

        assert_eq!(garments_a.len(), 1);
        assert_eq!(garments_a[0].id, "ga-1");
        assert_eq!(garments_b.len(), 1);
        assert_eq!(garments_b[0].id, "gb-1");
        assert_eq!(outfits_a.len(), 1);
        assert_eq!(outfits_a[0].id, "oa-1");
        assert_eq!(outfits_b.len(), 1);
        assert_eq!(outfits_b[0].id, "ob-1");
        assert!(store.list_garments().await.unwrap().is_empty());
        assert!(store.list_outfits().await.unwrap().is_empty());

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
