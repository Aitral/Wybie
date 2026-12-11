use std::collections::HashSet;

use crate::models::garment::{Garment, GarmentCategory, Season};
use crate::models::outfit::{OutfitProposal, OutfitRequest};
use crate::models::search::FoundItem;
use crate::tools::{
    BgRemover, StylistLlm, TaggedGarmentData, ToolError, ToolFuture, VisionTagger, WebScout,
};

const PNG_MAGIC: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

/// PNG RGBA 1x1 completamente transparente (cabecera + IHDR + IDAT + IEND válidos).
const MINIMAL_TRANSPARENT_PNG: [u8; 70] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x60, 0x60, 0x60, 0x60,
    0x00, 0x00, 0x00, 0x05, 0x00, 0x01, 0xA5, 0xF6, 0x45, 0x40, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

const MAX_OUTFIT_GARMENTS: usize = 3;
const MOCK_CDN_BASE: &str = "https://cdn.wybie.example/mock";
const MOCK_STORE_BASE: &str = "https://tienda.wybie.example";
const DEFAULT_SEARCH_QUERY: &str = "prenda esencial";

/// Implementación determinística de las herramientas IA para desarrollo y pruebas sin APIs externas.
#[derive(Debug, Clone, Default)]
pub struct MockTools;

impl BgRemover for MockTools {
    fn remove_background(&self, image_bytes: Vec<u8>, _filename: String) -> ToolFuture<'_, Vec<u8>> {
        Box::pin(async move {
            if image_bytes.starts_with(&PNG_MAGIC) {
                return Ok(image_bytes);
            }
            Ok(MINIMAL_TRANSPARENT_PNG.to_vec())
        })
    }
}

impl VisionTagger for MockTools {
    fn tag_garment(&self, _image_bytes: Vec<u8>, _mime_type: String) -> ToolFuture<'_, TaggedGarmentData> {
        Box::pin(async move {
            Ok(TaggedGarmentData {
                name: "Prenda subida".to_string(),
                category: GarmentCategory::Top,
                colors: vec!["neutro".to_string()],
                style_tags: vec!["casual".to_string(), "minimalista".to_string()],
                seasons: vec![Season::Primavera, Season::Otono],
            })
        })
    }

    fn extract_search_query(&self, _image_bytes: Vec<u8>, _mime_type: String) -> ToolFuture<'_, String> {
        Box::pin(async move { Ok("blazer oversize lana gris".to_string()) })
    }
}

const MOCK_SEARCH_SPECS: &[(&str, &str, &str, &str, GarmentCategory)] = &[
    ("corte sastre", "Atelier Wybie", "$1,290 MXN", "sastre", GarmentCategory::Outerwear),
    ("edición minimalista", "Casa Nube", "$890 MXN", "minimal", GarmentCategory::Top),
    ("tejido natural", "Estudio Brisa", "$1,050 MXN", "natural", GarmentCategory::Bottom),
];

impl WebScout for MockTools {
    fn search_shopping(&self, query: String) -> ToolFuture<'_, Vec<FoundItem>> {
        Box::pin(async move {
            let term = normalized_query(&query);
            let items = MOCK_SEARCH_SPECS
                .iter()
                .enumerate()
                .map(|(idx, (suffix, store, price, slug, category))| FoundItem {
                    title: format!("{term} {suffix}"),
                    store: (*store).to_string(),
                    price: Some((*price).to_string()),
                    image_url: format!("{MOCK_CDN_BASE}/item-{}-{slug}.png", idx + 1),
                    product_url: format!("{MOCK_STORE_BASE}/productos/{slug}-{}", idx + 1),
                    category_hint: Some(category.clone()),
                })
                .collect();
            Ok(items)
        })
    }

    fn extract_from_link(&self, url: String) -> ToolFuture<'_, FoundItem> {
        Box::pin(async move {
            if url.trim().is_empty() {
                return Err(ToolError::new(
                    "La URL de la prenda no puede estar vacía.",
                    "URL vacía en MockTools::extract_from_link",
                ));
            }
            Ok(FoundItem {
                title: "Gabardina ligera de algodón".to_string(),
                store: "Tienda Destacada".to_string(),
                price: Some("$1,450 MXN".to_string()),
                image_url: format!("{MOCK_CDN_BASE}/link-preview.png"),
                product_url: url,
                category_hint: Some(GarmentCategory::Outerwear),
            })
        })
    }
}

impl StylistLlm for MockTools {
    fn generate_outfits(
        &self,
        closet: Vec<Garment>,
        request: OutfitRequest,
        _reference_bytes: Option<(Vec<u8>, String)>,
    ) -> ToolFuture<'_, Vec<OutfitProposal>> {
        Box::pin(async move {
            if closet.is_empty() {
                return Err(ToolError::new(
                    "Tu clóset está vacío. Agrega al menos una prenda para armar looks.",
                    "closet vacío en MockTools::generate_outfits",
                ));
            }
            let secondary_offset = usize::from(closet.len() > 1);
            let primary_ids = select_garment_ids(&closet, &request.anchor_garment_ids, 0);
            let secondary_ids =
                select_garment_ids(&closet, &request.anchor_garment_ids, secondary_offset);
            Ok(vec![
                build_look(1, &request, primary_ids, None),
                build_look(
                    2,
                    &request,
                    secondary_ids,
                    Some(format!("blazer estructurado {}", request.style)),
                ),
            ])
        })
    }
}

fn normalized_query(query: &str) -> &str {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return DEFAULT_SEARCH_QUERY;
    }
    trimmed
}

fn select_garment_ids(closet: &[Garment], anchors: &[String], rotation: usize) -> Vec<String> {
    let valid_ids: HashSet<&str> = closet.iter().map(|g| g.id.as_str()).collect();
    let mut selected = Vec::with_capacity(MAX_OUTFIT_GARMENTS);
    for anchor in anchors {
        if valid_ids.contains(anchor.as_str()) {
            push_unique_id(&mut selected, anchor);
        }
    }
    let total = closet.len();
    for offset in 0..total {
        if selected.len() >= MAX_OUTFIT_GARMENTS {
            break;
        }
        push_unique_id(&mut selected, &closet[(offset + rotation) % total].id);
    }
    selected
}

fn push_unique_id(selected: &mut Vec<String>, id: &str) {
    if selected.len() >= MAX_OUTFIT_GARMENTS || selected.iter().any(|existing| existing == id) {
        return;
    }
    selected.push(id.to_string());
}

const MOCK_LOOK_TEMPLATES: &[(&str, &str, [&str; 3])] = &[
    ("Equilibrio", "con silueta limpia y proporciones relajadas.", ["#1F2421", "#DCE1DE", "#9CC5A1"]),
    ("Capas", "con contraste suave sumando una pieza exterior clave.", ["#2B2D42", "#EDF2F4", "#C89F7B"]),
];

fn build_look(
    index: usize,
    request: &OutfitRequest,
    garment_ids: Vec<String>,
    missing_piece_query: Option<String>,
) -> OutfitProposal {
    let (prefix, note_suffix, palette) = MOCK_LOOK_TEMPLATES[index - 1];
    OutfitProposal {
        id: format!("mock-look-{index}"),
        title: format!("{prefix} {} para {}", request.style, request.occasion),
        garment_ids,
        editorial_note: format!("Propuesta {} pensada para {} {note_suffix}", request.style, request.occasion),
        palette: palette.into_iter().map(str::to_string).collect(),
        missing_piece_query,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_garment(id: &str, category: GarmentCategory) -> Garment {
        Garment {
            id: id.to_string(),
            name: format!("Prenda {id}"),
            image_url: format!("/assets/mock/{id}.png"),
            original_url: format!("/assets/mock/{id}.png"),
            category,
            colors: vec!["negro".to_string()],
            style_tags: vec!["minimalista".to_string()],
            seasons: vec![Season::Otono],
        }
    }

    fn sample_request(anchors: Vec<&str>) -> OutfitRequest {
        OutfitRequest {
            anchor_garment_ids: anchors.into_iter().map(String::from).collect(),
            occasion: "cena casual".to_string(),
            season: Season::Otono,
            style: "minimalista".to_string(),
            reference_image_url: None,
        }
    }

    #[tokio::test]
    async fn bg_remover_preserves_png_and_converts_non_png() {
        let tools = MockTools;
        let png_bytes = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x01];
        let kept = tools
            .remove_background(png_bytes.clone(), "top.png".to_string())
            .await
            .unwrap();
        assert_eq!(kept, png_bytes);

        let jpg_bytes = vec![0xFF, 0xD8, 0xFF, 0xE0];
        let fallback = tools
            .remove_background(jpg_bytes, "top.jpg".to_string())
            .await
            .unwrap();
        assert!(fallback.starts_with(&PNG_MAGIC));
        assert_eq!(fallback.len(), MINIMAL_TRANSPARENT_PNG.len());
    }

    #[tokio::test]
    async fn vision_tagger_returns_expected_spanish_metadata() {
        let tools = MockTools;
        let tagged = tools
            .tag_garment(vec![1, 2, 3], "image/png".to_string())
            .await
            .unwrap();
        assert_eq!(tagged.name, "Prenda subida");
        assert_eq!(tagged.category, GarmentCategory::Top);
        assert_eq!(tagged.colors, vec!["neutro".to_string()]);
        assert_eq!(tagged.style_tags, vec!["casual", "minimalista"]);
        assert_eq!(tagged.seasons, vec![Season::Primavera, Season::Otono]);

        let query = tools
            .extract_search_query(vec![1, 2, 3], "image/jpeg".to_string())
            .await
            .unwrap();
        assert_eq!(query, "blazer oversize lana gris");
    }

    #[tokio::test]
    async fn web_scout_returns_three_items_and_extracts_link() {
        let tools = MockTools;
        let items = tools
            .search_shopping("gabardina beige".to_string())
            .await
            .unwrap();
        assert_eq!(items.len(), 3);
        assert!(items.iter().all(|item| {
            item.title.contains("gabardina beige")
                && item.image_url.starts_with(MOCK_CDN_BASE)
                && item.product_url.starts_with(MOCK_STORE_BASE)
        }));

        let target_url = "https://tienda.ejemplo.com/abrigo".to_string();
        let extracted = tools.extract_from_link(target_url.clone()).await.unwrap();
        assert_eq!(extracted.product_url, target_url);
    }

    #[tokio::test]
    async fn stylist_llm_errors_on_empty_closet_and_prioritizes_valid_anchors() {
        let tools = MockTools;
        let err = tools
            .generate_outfits(vec![], sample_request(vec![]), None)
            .await
            .unwrap_err();
        assert!(!err.user_message.is_empty());

        let closet = vec![
            sample_garment("g1", GarmentCategory::Top),
            sample_garment("g2", GarmentCategory::Bottom),
            sample_garment("g3", GarmentCategory::Outerwear),
            sample_garment("g4", GarmentCategory::Shoes),
        ];
        let request = sample_request(vec!["g3", "inexistente"]);
        let proposals = tools.generate_outfits(closet, request, None).await.unwrap();
        assert_eq!(proposals.len(), 2);

        let valid_set: HashSet<&str> = ["g1", "g2", "g3", "g4"].into_iter().collect();
        for proposal in &proposals {
            assert!(!proposal.garment_ids.is_empty());
            assert!(proposal.garment_ids.len() <= MAX_OUTFIT_GARMENTS);
            assert!(proposal.garment_ids.contains(&"g3".to_string()));
            assert!(proposal
                .garment_ids
                .iter()
                .all(|id| valid_set.contains(id.as_str())));
            assert!(proposal.title.contains("minimalista"));
            assert!(proposal.editorial_note.contains("cena casual"));
            assert!(proposal.palette.iter().all(|hex| hex.starts_with('#')));
        }
        assert!(proposals[0].missing_piece_query.is_none());
        assert!(proposals[1].missing_piece_query.is_some());
    }
}
