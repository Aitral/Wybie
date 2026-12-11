use std::path::{Path, PathBuf};

use crate::error::AppError;

pub const RAW_SUBDIR: &str = "uploads/raw";
pub const CLEAN_SUBDIR: &str = "uploads/clean";
pub const RAW_URL_PREFIX: &str = "/uploads/raw";
pub const CLEAN_URL_PREFIX: &str = "/uploads/clean";

const JPEG_MAGIC: [u8; 3] = [0xFF, 0xD8, 0xFF];
const PNG_MAGIC: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
const RIFF_MAGIC: &[u8; 4] = b"RIFF";
const WEBP_MAGIC: &[u8; 4] = b"WEBP";
const WEBP_TAG_OFFSET: usize = 8;
const WEBP_HEADER_LEN: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Jpeg,
    Png,
    Webp,
}

impl ImageFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
        }
    }

    pub fn mime_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }
}

pub fn validate_image(bytes: &[u8], max_bytes: usize) -> Result<ImageFormat, AppError> {
    if bytes.is_empty() {
        return Err(AppError::bad_request("El archivo de imagen está vacío."));
    }

    if bytes.len() > max_bytes {
        return Err(AppError::bad_request(
            "La imagen excede el tamaño máximo permitido.",
        ));
    }

    detect_image_format(bytes).ok_or_else(|| {
        AppError::bad_request("Formato de imagen no permitido. Usa JPG, PNG o WEBP.")
    })
}

pub async fn save_raw_image(
    data_dir: &Path,
    id: &str,
    bytes: &[u8],
    max_bytes: usize,
) -> Result<(PathBuf, String, ImageFormat), AppError> {
    let format = validate_image(bytes, max_bytes)?;
    let filename = format!("{id}.{}", format.extension());
    let dir = data_dir.join(RAW_SUBDIR);
    let file_path = write_image_file(&dir, &filename, bytes).await?;
    let public_url = format!("{RAW_URL_PREFIX}/{filename}");

    Ok((file_path, public_url, format))
}

pub async fn save_clean_png(
    data_dir: &Path,
    id: &str,
    png_bytes: &[u8],
) -> Result<(PathBuf, String), AppError> {
    if !png_bytes.starts_with(&PNG_MAGIC) {
        return Err(AppError::bad_request(
            "La imagen procesada no corresponde a un PNG válido.",
        ));
    }

    let filename = format!("{id}.{}", ImageFormat::Png.extension());
    let dir = data_dir.join(CLEAN_SUBDIR);
    let file_path = write_image_file(&dir, &filename, png_bytes).await?;
    let public_url = format!("{CLEAN_URL_PREFIX}/{filename}");

    Ok((file_path, public_url))
}

fn detect_image_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(&JPEG_MAGIC) {
        return Some(ImageFormat::Jpeg);
    }

    if bytes.starts_with(&PNG_MAGIC) {
        return Some(ImageFormat::Png);
    }

    let is_webp = bytes.len() >= WEBP_HEADER_LEN
        && &bytes[..RIFF_MAGIC.len()] == RIFF_MAGIC
        && &bytes[WEBP_TAG_OFFSET..WEBP_HEADER_LEN] == WEBP_MAGIC;

    if is_webp {
        return Some(ImageFormat::Webp);
    }

    None
}

async fn write_image_file(
    dir: &Path,
    filename: &str,
    bytes: &[u8],
) -> Result<PathBuf, AppError> {
    tokio::fs::create_dir_all(dir).await.map_err(|err| {
        AppError::internal(
            "No se pudo preparar el directorio de imágenes.",
            err.to_string(),
        )
    })?;

    let file_path = dir.join(filename);
    tokio::fs::write(&file_path, bytes).await.map_err(|err| {
        AppError::internal("No se pudo guardar la imagen en disco.", err.to_string())
    })?;

    Ok(file_path)
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    const TEST_MAX_BYTES: usize = 1024;

    fn sample_jpeg() -> Vec<u8> {
        vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10]
    }

    fn sample_png() -> Vec<u8> {
        vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00]
    }

    fn sample_webp() -> Vec<u8> {
        b"RIFF\x24\x00\x00\x00WEBPVP8 ".to_vec()
    }

    #[test]
    fn validate_rejects_empty_bytes() {
        let result = validate_image(&[], TEST_MAX_BYTES);
        assert!(result.is_err());
    }

    #[test]
    fn validate_rejects_oversized_bytes() {
        let mut oversized = sample_jpeg();
        oversized.resize(TEST_MAX_BYTES + 1, 0);

        let result = validate_image(&oversized, TEST_MAX_BYTES);
        assert!(result.is_err());
    }

    #[test]
    fn validate_rejects_unknown_format() {
        let result = validate_image(b"esto no es una imagen", TEST_MAX_BYTES);
        assert!(result.is_err());
    }

    #[test]
    fn validate_accepts_jpeg_png_and_webp() {
        let jpeg = validate_image(&sample_jpeg(), TEST_MAX_BYTES).unwrap();
        assert_eq!(jpeg, ImageFormat::Jpeg);
        assert_eq!(jpeg.extension(), "jpg");
        assert_eq!(jpeg.mime_type(), "image/jpeg");

        let png = validate_image(&sample_png(), TEST_MAX_BYTES).unwrap();
        assert_eq!(png, ImageFormat::Png);
        assert_eq!(png.extension(), "png");
        assert_eq!(png.mime_type(), "image/png");

        let webp = validate_image(&sample_webp(), TEST_MAX_BYTES).unwrap();
        assert_eq!(webp, ImageFormat::Webp);
        assert_eq!(webp.extension(), "webp");
        assert_eq!(webp.mime_type(), "image/webp");
    }

    #[tokio::test]
    async fn save_raw_and_clean_images_in_temp_dir() {
        let temp_dir = std::env::temp_dir().join(format!("wybie_files_test_{}", Uuid::new_v4()));
        let jpeg_bytes = sample_jpeg();
        let png_bytes = sample_png();

        let (raw_path, raw_url, format) =
            save_raw_image(&temp_dir, "garment-1", &jpeg_bytes, TEST_MAX_BYTES)
                .await
                .unwrap();
        assert_eq!(format, ImageFormat::Jpeg);
        assert_eq!(raw_url, "/uploads/raw/garment-1.jpg");
        assert_eq!(tokio::fs::read(&raw_path).await.unwrap(), jpeg_bytes);

        let (clean_path, clean_url) = save_clean_png(&temp_dir, "garment-1", &png_bytes)
            .await
            .unwrap();
        assert_eq!(clean_url, "/uploads/clean/garment-1.png");
        assert_eq!(tokio::fs::read(&clean_path).await.unwrap(), png_bytes);

        let invalid_clean = save_clean_png(&temp_dir, "garment-2", &jpeg_bytes).await;
        assert!(invalid_clean.is_err());

        let _ = tokio::fs::remove_dir_all(&temp_dir).await;
    }
}
