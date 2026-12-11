use std::collections::HashSet;

use serde_json::Value;
use uuid::Uuid;

use crate::models::garment::{Garment, GarmentCategory, Season};
use crate::models::outfit::OutfitProposal;
use crate::tools::{TaggedGarmentData, ToolError};

const MAX_GARMENT_NAME_LEN: usize = 80;
const MARKDOWN_FENCE: &str = "```";
const FALLBACK_NAME: &str = "Prenda catalogada";
const FALLBACK_COLOR: &str = "neutro";
const FALLBACK_TAG: &str = "versátil";
const FALLBACK_OUTFIT_TITLE: &str = "Propuesta editorial";
const FALLBACK_EDITORIAL_NOTE: &str = "Combinación equilibrada adaptada a tu ocasión.";
const DEFAULT_PALETTE: [&str; 3] = ["#FFFFFF", "#0A0A0A", "#0047AB"];
const ERR_GEMINI_RESPONSE: &str = "La respuesta del servicio de IA tuvo un formato inesperado.";
const ERR_PARSE_GARMENT: &str = "No se pudo interpretar la clasificación de la prenda.";
const ERR_PARSE_QUERY: &str = "No se pudo extraer una búsqueda válida de la imagen.";
const ERR_PARSE_OUTFITS: &str = "No se pudo interpretar las propuestas de outfits.";
const ERR_NO_VALID_OUTFITS: &str = "Las propuestas no incluyeron prendas válidas de tu clóset.";

/// Extrae `candidates[0].content.parts[0].text` y retira fences markdown si existen.
pub fn extract_response_text(body: &Value) -> Result<String, ToolError> {
    let raw = body.pointer("/candidates/0/content/parts/0/text").and_then(Value::as_str)
        .ok_or_else(|| ToolError::new(ERR_GEMINI_RESPONSE, "Falta candidates[0].content.parts[0].text"))?;
    let cleaned = strip_markdown_fences(raw);
    if cleaned.is_empty() { return Err(ToolError::new(ERR_GEMINI_RESPONSE, "Texto de respuesta vacío")); }
    Ok(cleaned.to_string())
}

/// Parsea y normaliza `{ name, category, colors, style_tags, seasons }` de una prenda.
pub fn parse_tagged_garment(raw_json: &str) -> Result<TaggedGarmentData, ToolError> {
    let value: Value = serde_json::from_str(strip_markdown_fences(raw_json))
        .map_err(|err| ToolError::new(ERR_PARSE_GARMENT, format!("JSON inválido: {err}")))?;
    if !value.is_object() { return Err(ToolError::new(ERR_PARSE_GARMENT, "No es un objeto JSON")); }
    let raw_name = opt_str(value.get("name")).unwrap_or_else(|| FALLBACK_NAME.to_string());
    Ok(TaggedGarmentData {
        name: raw_name.chars().take(MAX_GARMENT_NAME_LEN).collect::<String>().trim_end().to_string(),
        category: normalize_category(value.get("category").and_then(Value::as_str)),
        colors: normalize_list(value.get("colors"), FALLBACK_COLOR),
        style_tags: normalize_list(value.get("style_tags"), FALLBACK_TAG),
        seasons: normalize_seasons(value.get("seasons")),
    })
}

/// Extrae `{ query }` no vacío o acepta texto plano limpio de una sola línea.
pub fn parse_search_query(raw_json: &str) -> Result<String, ToolError> {
    let cleaned = strip_markdown_fences(raw_json);
    if cleaned.is_empty() { return Err(ToolError::new(ERR_PARSE_QUERY, "Respuesta vacía")); }
    if let Ok(value) = serde_json::from_str::<Value>(cleaned) {
        return opt_str(value.get("query")).ok_or_else(|| ToolError::new(ERR_PARSE_QUERY, "Campo query vacío"));
    }
    if cleaned.starts_with('{') || cleaned.starts_with('[') || cleaned.contains('\n') {
        return Err(ToolError::new(ERR_PARSE_QUERY, "JSON corrupto en búsqueda visual"));
    }
    let plain = cleaned.trim_matches('"').trim();
    if plain.is_empty() { Err(ToolError::new(ERR_PARSE_QUERY, "Consulta en blanco")) } else { Ok(plain.into()) }
}

/// Parsea `{ outfits: [...] }`, filtra `garment_ids` contra `closet` y normaliza paletas hex.
pub fn parse_outfits(raw_json: &str, closet: &[Garment]) -> Result<Vec<OutfitProposal>, ToolError> {
    let value: Value = serde_json::from_str(strip_markdown_fences(raw_json))
        .map_err(|err| ToolError::new(ERR_PARSE_OUTFITS, format!("JSON inválido: {err}")))?;
    let raw_outfits = value.get("outfits").and_then(Value::as_array)
        .ok_or_else(|| ToolError::new(ERR_PARSE_OUTFITS, "Falta el arreglo outfits"))?;
    let valid_ids: HashSet<&str> = closet.iter().map(|g| g.id.as_str()).collect();
    let proposals: Vec<OutfitProposal> =
        raw_outfits.iter().filter_map(|item| build_outfit_proposal(item, &valid_ids)).collect();
    if proposals.is_empty() { return Err(ToolError::new(ERR_NO_VALID_OUTFITS, "Sin outfits válidos")); }
    Ok(proposals)
}

fn strip_markdown_fences(raw: &str) -> &str {
    let trimmed = raw.trim();
    let Some(rest) = trimmed.strip_prefix(MARKDOWN_FENCE) else { return trimmed };
    let after_open = match rest.find('\n') {
        Some(idx) => &rest[idx + 1..],
        None => rest.strip_prefix("json").or_else(|| rest.strip_prefix("JSON")).unwrap_or(rest),
    };
    after_open.trim().strip_suffix(MARKDOWN_FENCE).unwrap_or(after_open).trim()
}

fn build_outfit_proposal(item: &Value, valid_ids: &HashSet<&str>) -> Option<OutfitProposal> {
    let garment_ids = collect_unique(item.get("garment_ids"), |id| valid_ids.contains(id).then(|| id.to_string()));
    if garment_ids.is_empty() { return None; }
    Some(OutfitProposal {
        id: Uuid::new_v4().to_string(),
        title: opt_str(item.get("title")).unwrap_or_else(|| FALLBACK_OUTFIT_TITLE.to_string()),
        garment_ids,
        editorial_note: opt_str(item.get("editorial_note")).unwrap_or_else(|| FALLBACK_EDITORIAL_NOTE.to_string()),
        palette: normalize_palette(item.get("palette")),
        missing_piece_query: opt_str(item.get("missing_piece_query")),
    })
}

fn normalize_category(raw: Option<&str>) -> GarmentCategory {
    match normalize_token(raw.unwrap_or("")).as_str() {
        "bottom" | "bottoms" | "pantalon" | "pantalones" | "jeans" | "falda" | "short"
        | "shorts" | "inferior" => GarmentCategory::Bottom,
        "outerwear" | "chamarra" | "chaqueta" | "abrigo" | "gabardina" | "blazer"
        | "saco" | "cardigan" => GarmentCategory::Outerwear,
        "shoes" | "shoe" | "calzado" | "zapato" | "zapatos" | "bota" | "botas"
        | "tenis" | "zapatillas" | "sneakers" | "mocasines" => GarmentCategory::Shoes,
        "dress" | "dresses" | "vestido" | "vestidos" | "mono" => GarmentCategory::Dress,
        "accessory" | "accessories" | "accesorio" | "accesorios" | "bolso" | "bolsa"
        | "cartera" | "cinturon" | "sombrero" | "bufanda" => GarmentCategory::Accessory,
        _ => GarmentCategory::Top,
    }
}

fn normalize_seasons(field: Option<&Value>) -> Vec<Season> {
    let seasons = collect_unique(field, |item| match normalize_token(item).as_str() {
        "primavera" | "spring" => Some(Season::Primavera),
        "verano" | "summer" => Some(Season::Verano),
        "otono" | "fall" | "autumn" => Some(Season::Otono),
        "invierno" | "winter" => Some(Season::Invierno),
        _ => None,
    });
    if seasons.is_empty() { vec![Season::Primavera, Season::Otono] } else { seasons }
}

fn normalize_list(field: Option<&Value>, fallback: &str) -> Vec<String> {
    let list = collect_unique(field, |s| (!s.is_empty()).then(|| s.to_lowercase()));
    if list.is_empty() { vec![fallback.to_string()] } else { list }
}

fn normalize_palette(field: Option<&Value>) -> Vec<String> {
    let colors = collect_unique(field, |item| {
        let hex = item.strip_prefix('#').unwrap_or(item);
        (hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| format!("#{}", hex.to_ascii_uppercase()))
    });
    if colors.is_empty() { DEFAULT_PALETTE.map(str::to_string).to_vec() } else { colors }
}

fn collect_unique<T: PartialEq>(field: Option<&Value>, map_fn: impl Fn(&str) -> Option<T>) -> Vec<T> {
    let mut out = Vec::new();
    for raw in field.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::trim) {
        let Some(val) = map_fn(raw) else { continue };
        if !out.contains(&val) { out.push(val); }
    }
    out
}

fn opt_str(field: Option<&Value>) -> Option<String> {
    field.and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn normalize_token(raw: &str) -> String {
    raw.trim().to_lowercase().chars().map(|ch| match ch {
        'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', 'ñ' => 'n', c => c,
    }).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn sample_closet() -> Vec<Garment> {
        vec![
            Garment {
                id: "g-1".to_string(),
                name: "Camisa blanca".to_string(),
                image_url: "/uploads/clean/g-1.png".to_string(),
                original_url: "/uploads/raw/g-1.jpg".to_string(),
                category: GarmentCategory::Top,
                colors: vec!["blanco".to_string()],
                style_tags: vec!["minimalista".to_string()],
                seasons: vec![Season::Primavera, Season::Verano],
            },
            Garment {
                id: "g-2".to_string(),
                name: "Pantalón sastre negro".to_string(),
                image_url: "/uploads/clean/g-2.png".to_string(),
                original_url: "/uploads/raw/g-2.jpg".to_string(),
                category: GarmentCategory::Bottom,
                colors: vec!["negro".to_string()],
                style_tags: vec!["editorial".to_string()],
                seasons: vec![Season::Otono, Season::Invierno],
            },
        ]
    }

    #[test]
    fn extract_response_text_handles_clean_and_markdown_fenced_json() {
        let body = json!({
            "candidates": [{
                "content": { "parts": [{ "text": "```json\n{\"query\":\"gabardina beige\"}\n```" }] }
            }]
        });
        let text = extract_response_text(&body).expect("debe extraer texto sin fences");
        assert_eq!(text, "{\"query\":\"gabardina beige\"}");

        let plain_body = json!({
            "candidates": [{ "content": { "parts": [{ "text": "  {\"ok\":true}  " }] } }]
        });
        assert_eq!(extract_response_text(&plain_body).unwrap(), "{\"ok\":true}");
        assert!(extract_response_text(&json!({ "candidates": [] })).is_err());
    }

    #[test]
    fn parse_tagged_garment_handles_clean_fenced_spanish_synonyms_and_truncation() {
        let long_name = "Á".repeat(95);
        let fenced = format!(
            "```json\n{{\"name\":\"{long_name}\",\"category\":\"Pantalón\",\"colors\":[\"Azul Marino\",\"azul marino\"],\"style_tags\":[],\"seasons\":[\"Otoño\",\"INVIERNO\",\"desconocida\"]}}\n```"
        );
        let tagged = parse_tagged_garment(&fenced).expect("debe parsear json con fences");
        assert_eq!(tagged.name.chars().count(), MAX_GARMENT_NAME_LEN);
        assert_eq!(tagged.category, GarmentCategory::Bottom);
        assert_eq!(tagged.colors, vec!["azul marino"]);
        assert_eq!(tagged.style_tags, vec![FALLBACK_TAG]);
        assert_eq!(tagged.seasons, vec![Season::Otono, Season::Invierno]);

        let cases = [
            ("camisa", GarmentCategory::Top),
            ("Blusa", GarmentCategory::Top),
            ("Falda", GarmentCategory::Bottom),
            ("chamarra", GarmentCategory::Outerwear),
            ("Chaqueta", GarmentCategory::Outerwear),
            ("Abrigo", GarmentCategory::Outerwear),
            ("calzado", GarmentCategory::Shoes),
            ("zapatos", GarmentCategory::Shoes),
            ("Botas", GarmentCategory::Shoes),
            ("vestido", GarmentCategory::Dress),
            ("accesorio", GarmentCategory::Accessory),
            ("Bolso", GarmentCategory::Accessory),
            ("desconocida", GarmentCategory::Top),
        ];
        for (raw_cat, expected) in cases {
            let payload = json!({
                "name": "",
                "category": raw_cat,
                "colors": [],
                "style_tags": ["Casual"],
                "seasons": []
            })
            .to_string();
            let parsed = parse_tagged_garment(&payload).expect("debe mapear sinónimo");
            assert_eq!(parsed.name, FALLBACK_NAME);
            assert_eq!(parsed.category, expected);
            assert_eq!(parsed.colors, vec![FALLBACK_COLOR]);
            assert_eq!(parsed.seasons, vec![Season::Primavera, Season::Otono]);
        }
    }

    #[test]
    fn parse_tagged_garment_rejects_corrupt_json() {
        assert!(parse_tagged_garment("{no es json válido").is_err());
        assert!(parse_tagged_garment("").is_err());
    }

    #[test]
    fn parse_search_query_handles_json_fences_plain_text_and_errors() {
        assert_eq!(
            parse_search_query(r#"{"query":"abrigo lana camel mujer"}"#).unwrap(),
            "abrigo lana camel mujer"
        );
        assert_eq!(
            parse_search_query("```json\n{\"query\":\"mocasines piel negros\"}\n```").unwrap(),
            "mocasines piel negros"
        );
        assert_eq!(
            parse_search_query("bolso estructurado café").unwrap(),
            "bolso estructurado café"
        );
        assert!(parse_search_query(r#"{"query":"   "}"#).is_err());
        assert!(parse_search_query("{corrupto").is_err());
        assert!(parse_search_query("linea 1\nlinea 2").is_err());
    }

    #[test]
    fn parse_outfits_filters_hallucinated_ids_and_normalizes_palette() {
        let closet = sample_closet();
        let raw = r##"```json
        {
          "outfits": [
            {
              "title": "Look alucinado",
              "garment_ids": ["inventado-1", "inventado-2"],
              "editorial_note": "No debería quedar.",
              "palette": ["#112233"]
            },
            {
              "title": "Minimalismo de galería",
              "garment_ids": ["g-1", "inventado-99", "g-1", "g-2"],
              "editorial_note": "Contraste blanco y negro.",
              "palette": ["0047ab", "rojo-invalido", "#ffffff"],
              "missing_piece_query": "mocasines piel negros"
            }
          ]
        }
        ```"##;

        let proposals = parse_outfits(raw, &closet).expect("debe conservar propuesta válida");
        assert_eq!(proposals.len(), 1);
        let proposal = &proposals[0];
        assert!(!proposal.id.is_empty());
        assert!(Uuid::parse_str(&proposal.id).is_ok());
        assert_eq!(proposal.title, "Minimalismo de galería");
        assert_eq!(proposal.garment_ids, vec!["g-1", "g-2"]);
        assert_eq!(proposal.palette, vec!["#0047AB", "#FFFFFF"]);
        assert_eq!(proposal.missing_piece_query.as_deref(), Some("mocasines piel negros"));

        let fallback_palette_raw = r##"{
          "outfits": [{
            "title": "Look neutro",
            "garment_ids": ["g-2"],
            "editorial_note": "Base oscura.",
            "palette": ["azul", "#12"]
          }]
        }"##;
        let with_fallback = parse_outfits(fallback_palette_raw, &closet).unwrap();
        assert_eq!(with_fallback[0].palette, vec!["#FFFFFF", "#0A0A0A", "#0047AB"]);

        let all_hallucinated = r#"{"outfits":[{"title":"X","garment_ids":["fake"]}]}"#;
        assert!(parse_outfits(all_hallucinated, &closet).is_err());
        assert!(parse_outfits("{corrupt", &closet).is_err());
    }
}
