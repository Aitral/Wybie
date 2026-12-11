use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::Serialize;
use uuid::Uuid;

use crate::error::AppError;

const CACHE_SUBDIR: &str = "cache";
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MAX_SEGMENT_LEN: usize = 64;

const ERR_INVALID_SEGMENT: &str = "Clave de caché inválida.";
const ERR_CACHE_READ: &str = "No se pudo leer el archivo de caché.";
const ERR_CACHE_DIR: &str = "No se pudo preparar la carpeta de caché.";
const ERR_CACHE_WRITE: &str = "No se pudo guardar en caché.";
const ERR_CACHE_SERIALIZE: &str = "No se pudo serializar el valor de caché.";
const ERR_CACHE_DESERIALIZE: &str = "El archivo de caché tiene formato inválido.";

/// Caché simple en disco por namespace y clave determinista.
#[derive(Clone)]
pub struct DiskCache {
    base_dir: PathBuf,
}

impl DiskCache {
    /// Crea una instancia de caché bajo `<data_dir>/cache`.
    pub fn new(data_dir: &Path) -> Self {
        Self {
            base_dir: data_dir.join(CACHE_SUBDIR),
        }
    }

    /// Calcula una clave hex FNV-1a de 64 bits a partir de bytes arbitrarios.
    pub fn key_for_bytes(bytes: &[u8]) -> String {
        let mut hash = FNV_OFFSET_BASIS;
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        format!("{hash:016x}")
    }

    /// Calcula una clave determinista normalizando espacios y mayúsculas.
    pub fn key_for_str(value: &str) -> String {
        let normalized = value.trim().to_ascii_lowercase();
        Self::key_for_bytes(normalized.as_bytes())
    }

    /// Lee bytes cacheados si existen; devuelve `Ok(None)` cuando no hay entrada.
    pub async fn get_bytes(&self, namespace: &str, key: &str) -> Result<Option<Vec<u8>>, AppError> {
        let path = self.entry_path(namespace, key)?;
        match tokio::fs::read(&path).await {
            Ok(bytes) => Ok(Some(bytes)),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(None),
            Err(err) => Err(AppError::internal(ERR_CACHE_READ, err.to_string())),
        }
    }

    /// Guarda bytes en caché usando escritura atómica y reemplazo seguro.
    pub async fn put_bytes(&self, namespace: &str, key: &str, data: &[u8]) -> Result<(), AppError> {
        let path = self.entry_path(namespace, key)?;
        let Some(parent) = path.parent() else {
            return Err(AppError::internal(ERR_CACHE_DIR, "ruta sin directorio padre"));
        };
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|err| AppError::internal(ERR_CACHE_DIR, err.to_string()))?;

        let temp_path = path.with_file_name(format!("{key}.tmp.{}", Uuid::new_v4()));
        tokio::fs::write(&temp_path, data)
            .await
            .map_err(|err| AppError::internal(ERR_CACHE_WRITE, err.to_string()))?;
        replace_cache_file(&temp_path, &path).await
    }

    /// Lee y deserializa un valor JSON cacheado si existe.
    pub async fn get_json<T: DeserializeOwned>(
        &self,
        namespace: &str,
        key: &str,
    ) -> Result<Option<T>, AppError> {
        let Some(bytes) = self.get_bytes(namespace, key).await? else {
            return Ok(None);
        };
        let value = serde_json::from_slice(&bytes)
            .map_err(|err| AppError::internal(ERR_CACHE_DESERIALIZE, err.to_string()))?;
        Ok(Some(value))
    }

    /// Serializa y almacena un valor JSON en caché.
    pub async fn put_json<T: Serialize>(
        &self,
        namespace: &str,
        key: &str,
        value: &T,
    ) -> Result<(), AppError> {
        let payload = serde_json::to_vec(value)
            .map_err(|err| AppError::internal(ERR_CACHE_SERIALIZE, err.to_string()))?;
        self.put_bytes(namespace, key, &payload).await
    }

    fn entry_path(&self, namespace: &str, key: &str) -> Result<PathBuf, AppError> {
        validate_segment(namespace)?;
        validate_segment(key)?;
        Ok(self.base_dir.join(namespace).join(key))
    }
}

fn validate_segment(segment: &str) -> Result<(), AppError> {
    if segment.is_empty() || segment.len() > MAX_SEGMENT_LEN {
        return Err(AppError::bad_request(ERR_INVALID_SEGMENT));
    }
    let valid = segment
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !valid {
        return Err(AppError::bad_request(ERR_INVALID_SEGMENT));
    }
    Ok(())
}

async fn replace_cache_file(temp_path: &Path, target_path: &Path) -> Result<(), AppError> {
    if tokio::fs::rename(temp_path, target_path).await.is_ok() {
        return Ok(());
    }
    // En Windows, rename falla si el destino existe; eliminamos antes de reintentar.
    if target_path.exists() {
        let _ = tokio::fs::remove_file(target_path).await;
    }
    if let Err(err) = tokio::fs::rename(temp_path, target_path).await {
        let _ = tokio::fs::remove_file(temp_path).await;
        return Err(AppError::internal(ERR_CACHE_WRITE, err.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};

    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    struct SampleEntry {
        label: String,
        count: u32,
    }

    fn temp_cache() -> (PathBuf, DiskCache) {
        let dir = std::env::temp_dir().join(format!("wybie_cache_test_{}", Uuid::new_v4()));
        let cache = DiskCache::new(&dir);
        (dir, cache)
    }

    #[test]
    fn key_generation_is_deterministic_and_normalized() {
        assert_eq!(DiskCache::key_for_bytes(b"abc"), DiskCache::key_for_bytes(b"abc"));
        assert_ne!(DiskCache::key_for_bytes(b"abc"), DiskCache::key_for_bytes(b"abd"));
        assert_eq!(DiskCache::key_for_str("  Camisa Azul "), DiskCache::key_for_str("camisa azul"));
        assert_eq!(DiskCache::key_for_bytes(b"test").len(), 16);
    }

    #[tokio::test]
    async fn bytes_roundtrip_and_miss_work() {
        let (dir, cache) = temp_cache();
        assert_eq!(cache.get_bytes("removebg", "missing").await.unwrap(), None);

        cache.put_bytes("removebg", "img_1", b"png-bytes").await.unwrap();
        assert_eq!(
            cache.get_bytes("removebg", "img_1").await.unwrap(),
            Some(b"png-bytes".to_vec())
        );

        cache.put_bytes("removebg", "img_1", b"updated-bytes").await.unwrap();
        assert_eq!(
            cache.get_bytes("removebg", "img_1").await.unwrap(),
            Some(b"updated-bytes".to_vec())
        );

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn json_roundtrip_works() {
        let (dir, cache) = temp_cache();
        let entry = SampleEntry {
            label: "Zapatos".to_string(),
            count: 3,
        };
        cache.put_json("serper", "query_1", &entry).await.unwrap();
        let loaded: Option<SampleEntry> = cache.get_json("serper", "query_1").await.unwrap();
        assert_eq!(loaded, Some(entry));
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn rejects_path_traversal_and_invalid_segments() {
        let (dir, cache) = temp_cache();
        for bad in ["", "../etc", "a/b", "a\\b", "key.json", &"x".repeat(MAX_SEGMENT_LEN + 1)] {
            assert!(cache.get_bytes(bad, "ok").await.is_err());
            assert!(cache.get_bytes("ok", bad).await.is_err());
            assert!(cache.put_bytes(bad, "ok", b"1").await.is_err());
            assert!(cache.put_bytes("ok", bad, b"1").await.is_err());
        }
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
