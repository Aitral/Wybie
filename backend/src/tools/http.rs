use std::future::Future;
use std::time::Duration;

use crate::tools::ToolError;

pub const RETRY_BACKOFF_MS: u64 = 350;
const POOL_IDLE_TIMEOUT_SECS: u64 = 30;
const TCP_KEEPALIVE_SECS: u64 = 15;

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Construye un cliente HTTP compartido con pool corto y HTTP/1.1 para evitar sockets muertos.
pub fn build_http_client(timeout_secs: u64) -> Result<reqwest::Client, ToolError> {
    reqwest::Client::builder()
        .pool_idle_timeout(Duration::from_secs(POOL_IDLE_TIMEOUT_SECS))
        .tcp_keepalive(Duration::from_secs(TCP_KEEPALIVE_SECS))
        .http1_only()
        .timeout(Duration::from_secs(timeout_secs))
        .build()
        .map_err(|err| {
            ToolError::new(
                "No se pudo inicializar el cliente HTTP.",
                format!("Error creando reqwest::Client: {err}"),
            )
        })
}

/// Codifica un arreglo de bytes en Base64 estándar según RFC 4648.
pub fn encode_base64(input: &[u8]) -> String {
    if input.is_empty() {
        return String::new();
    }

    let capacity = input.len().div_ceil(3) * 4;
    let mut output = String::with_capacity(capacity);

    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let packed = (b0 << 16) | (b1 << 8) | b2;

        output.push(BASE64_ALPHABET[((packed >> 18) & 0x3F) as usize] as char);
        output.push(BASE64_ALPHABET[((packed >> 12) & 0x3F) as usize] as char);
        output.push(encode_optional_sextet(chunk.len() > 1, (packed >> 6) & 0x3F));
        output.push(encode_optional_sextet(chunk.len() > 2, packed & 0x3F));
    }

    output
}

fn encode_optional_sextet(present: bool, index: u32) -> char {
    if !present {
        return '=';
    }
    BASE64_ALPHABET[index as usize] as char
}

/// Indica si el código HTTP recibido amerita un único reintento (429 o 503).
pub fn is_retryable_status(status: reqwest::StatusCode) -> bool {
    matches!(
        status,
        reqwest::StatusCode::TOO_MANY_REQUESTS | reqwest::StatusCode::SERVICE_UNAVAILABLE
    )
}

/// Ejecuta una petición HTTP y reintenta una vez ante 429/503 o errores transitorios de conexión.
pub async fn send_with_single_retry<F, Fut>(
    mut make_req: F,
) -> Result<reqwest::Response, reqwest::Error>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<reqwest::Response, reqwest::Error>>,
{
    match make_req().await {
        Ok(response) if !is_retryable_status(response.status()) => return Ok(response),
        Ok(_) => {}
        Err(err) if err.is_request() || err.is_connect() => {}
        Err(err) => return Err(err),
    }

    // Se usa spawn_blocking porque tokio en Cargo.toml no habilita la feature "time".
    let _ = tokio::task::spawn_blocking(|| {
        std::thread::sleep(Duration::from_millis(RETRY_BACKOFF_MS));
    })
    .await;

    make_req().await
}

#[cfg(test)]
mod tests {
    use reqwest::StatusCode;

    use super::{build_http_client, encode_base64, is_retryable_status};

    #[test]
    fn encodes_rfc4648_base64_vectors() {
        assert_eq!(encode_base64(b""), "");
        assert_eq!(encode_base64(b"f"), "Zg==");
        assert_eq!(encode_base64(b"fo"), "Zm8=");
        assert_eq!(encode_base64(b"foo"), "Zm9v");
        assert_eq!(encode_base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn detects_retryable_http_statuses() {
        assert!(is_retryable_status(StatusCode::TOO_MANY_REQUESTS));
        assert!(is_retryable_status(StatusCode::SERVICE_UNAVAILABLE));
        assert!(!is_retryable_status(StatusCode::OK));
        assert!(!is_retryable_status(StatusCode::FORBIDDEN));
        assert!(!is_retryable_status(StatusCode::INTERNAL_SERVER_ERROR));
    }

    #[test]
    fn builds_http_client_successfully() {
        assert!(build_http_client(15).is_ok());
    }
}
