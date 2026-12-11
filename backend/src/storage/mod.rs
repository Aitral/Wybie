pub mod auth_store;
pub mod cache;
pub mod crypto;
pub mod files;
pub mod json_store;
pub mod seed;

use crate::error::AppError;

pub const MAX_URL_LEN: usize = 2048;

const HTTP_SCHEME: &str = "http://";
const HTTPS_SCHEME: &str = "https://";
const EMPTY_URL_MSG: &str = "La URL no puede estar vacía.";
const TOO_LONG_URL_MSG: &str = "La URL excede la longitud máxima permitida.";
const INVALID_CHARS_URL_MSG: &str = "La URL contiene caracteres inválidos.";
const INVALID_SCHEME_HOST_MSG: &str =
    "La URL debe comenzar con http:// o https:// y tener un dominio válido.";

/// Valida que una URL externa use `http://` o `https://`, tenga host válido y no exceda el límite.
pub fn validate_http_url(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::bad_request(EMPTY_URL_MSG));
    }

    if trimmed.len() > MAX_URL_LEN {
        return Err(AppError::bad_request(TOO_LONG_URL_MSG));
    }

    if trimmed
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control())
    {
        return Err(AppError::bad_request(INVALID_CHARS_URL_MSG));
    }

    let Some(rest) = strip_http_scheme(trimmed) else {
        return Err(AppError::bad_request(INVALID_SCHEME_HOST_MSG));
    };

    if !has_valid_host(rest) {
        return Err(AppError::bad_request(INVALID_SCHEME_HOST_MSG));
    }

    Ok(trimmed.to_string())
}

fn strip_http_scheme(url: &str) -> Option<&str> {
    if let Some(prefix) = url.get(..HTTPS_SCHEME.len()) {
        if prefix.eq_ignore_ascii_case(HTTPS_SCHEME) {
            return Some(&url[HTTPS_SCHEME.len()..]);
        }
    }

    if let Some(prefix) = url.get(..HTTP_SCHEME.len()) {
        if prefix.eq_ignore_ascii_case(HTTP_SCHEME) {
            return Some(&url[HTTP_SCHEME.len()..]);
        }
    }

    None
}

fn has_valid_host(rest: &str) -> bool {
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return false;
    }

    let host_part = match authority.split_once('@') {
        Some((userinfo, host)) if !userinfo.is_empty() => host,
        Some(_) => return false,
        None => authority,
    };

    !host_part.is_empty() && !host_part.starts_with('.') && !host_part.starts_with(':')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_http_and_https_urls() {
        let http = validate_http_url("  http://example.com/camisa.jpg  ").unwrap();
        assert_eq!(http, "http://example.com/camisa.jpg");

        let https = validate_http_url("HTTPS://cdn.tienda.es:8443/img?size=lg#top").unwrap();
        assert_eq!(https, "HTTPS://cdn.tienda.es:8443/img?size=lg#top");
    }

    #[test]
    fn rejects_empty_and_oversized_urls() {
        assert!(validate_http_url("").is_err());
        assert!(validate_http_url("   ").is_err());

        let oversized = format!("https://example.com/{}", "a".repeat(MAX_URL_LEN));
        assert!(validate_http_url(&oversized).is_err());
    }

    #[test]
    fn rejects_disallowed_schemes_and_invalid_chars() {
        assert!(validate_http_url("javascript:alert(1)").is_err());
        assert!(validate_http_url("file:///etc/passwd").is_err());
        assert!(validate_http_url("https://example.com/mi camisa.jpg").is_err());
        assert!(validate_http_url("https://example.com/\nimg.jpg").is_err());
    }

    #[test]
    fn rejects_empty_or_malformed_hosts() {
        assert!(validate_http_url("https://").is_err());
        assert!(validate_http_url("http:///ruta").is_err());
        assert!(validate_http_url("https://?q=1").is_err());
        assert!(validate_http_url("https://#frag").is_err());
        assert!(validate_http_url("https://@example.com").is_err());
        assert!(validate_http_url("https://.example.com").is_err());
        assert!(validate_http_url("https://:8080/ruta").is_err());
    }
}
