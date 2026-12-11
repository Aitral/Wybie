use crate::error::AppError;
use crate::models::garment::{Garment, GarmentCategory, Season};
use crate::storage::json_store::JsonStore;

const MOCK_ASSET_PREFIX: &str = "/assets/mock";

struct SeedGarmentSpec {
    id: &'static str,
    name: &'static str,
    asset_file: &'static str,
    category: GarmentCategory,
    colors: &'static [&'static str],
    style_tags: &'static [&'static str],
    seasons: &'static [Season],
}

const SEED_GARMENTS: &[SeedGarmentSpec] = &[
    SeedGarmentSpec {
        id: "seed-top-1",
        name: "Camisa de lino blanca",
        asset_file: "camisa-lino.png",
        category: GarmentCategory::Top,
        colors: &["blanco", "marfil"],
        style_tags: &["minimalista", "casual", "oficina"],
        seasons: &[Season::Primavera, Season::Verano, Season::Otono],
    },
    SeedGarmentSpec {
        id: "seed-bottom-1",
        name: "Pantalón sastre beige",
        asset_file: "pantalon-sastre.png",
        category: GarmentCategory::Bottom,
        colors: &["beige", "arena"],
        style_tags: &["editorial", "oficina", "elegante"],
        seasons: &[Season::Primavera, Season::Otono, Season::Invierno],
    },
    SeedGarmentSpec {
        id: "seed-outerwear-1",
        name: "Gabardina clásica camel",
        asset_file: "gabardina-camel.png",
        category: GarmentCategory::Outerwear,
        colors: &["camel", "tierra"],
        style_tags: &["clásico", "urbano", "editorial"],
        seasons: &[Season::Otono, Season::Invierno, Season::Primavera],
    },
    SeedGarmentSpec {
        id: "seed-shoes-1",
        name: "Mocasines de piel negros",
        asset_file: "mocasines-negros.png",
        category: GarmentCategory::Shoes,
        colors: &["negro"],
        style_tags: &["minimalista", "oficina", "urbano"],
        seasons: &[Season::Primavera, Season::Otono, Season::Invierno],
    },
    SeedGarmentSpec {
        id: "seed-accessory-1",
        name: "Bolso estructurado café",
        asset_file: "bolso-cafe.png",
        category: GarmentCategory::Accessory,
        colors: &["café", "dorado"],
        style_tags: &["editorial", "clásico", "elegante"],
        seasons: &[
            Season::Primavera,
            Season::Verano,
            Season::Otono,
            Season::Invierno,
        ],
    },
];

/// Siembra 5 prendas iniciales de demostración cuando el clóset está vacío.
pub async fn seed_closet_if_empty(store: &JsonStore) -> Result<usize, AppError> {
    if !store.list_garments().await?.is_empty() {
        return Ok(0);
    }

    for spec in SEED_GARMENTS {
        store.add_garment(build_seed_garment(spec)).await?;
    }

    Ok(SEED_GARMENTS.len())
}

fn build_seed_garment(spec: &SeedGarmentSpec) -> Garment {
    let asset_url = format!("{MOCK_ASSET_PREFIX}/{}", spec.asset_file);
    Garment {
        id: spec.id.to_string(),
        name: spec.name.to_string(),
        image_url: asset_url.clone(),
        original_url: asset_url,
        category: spec.category.clone(),
        colors: spec.colors.iter().map(|c| (*c).to_string()).collect(),
        style_tags: spec.style_tags.iter().map(|t| (*t).to_string()).collect(),
        seasons: spec.seasons.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use uuid::Uuid;

    use super::*;

    fn create_test_store() -> (PathBuf, JsonStore) {
        let dir = std::env::temp_dir().join(format!("wybie_seed_test_{}", Uuid::new_v4()));
        let store = JsonStore::new(&dir);
        (dir, store)
    }

    #[tokio::test]
    async fn seeds_five_garments_covering_core_categories_when_empty() {
        let (dir, store) = create_test_store();

        let inserted = seed_closet_if_empty(&store).await.unwrap();
        assert_eq!(inserted, 5);

        let garments = store.list_garments().await.unwrap();
        assert_eq!(garments.len(), 5);

        let categories: Vec<&GarmentCategory> = garments.iter().map(|g| &g.category).collect();
        assert!(categories.contains(&&GarmentCategory::Top));
        assert!(categories.contains(&&GarmentCategory::Bottom));
        assert!(categories.contains(&&GarmentCategory::Outerwear));
        assert!(categories.contains(&&GarmentCategory::Shoes));
        assert!(categories.contains(&&GarmentCategory::Accessory));
        assert!(garments
            .iter()
            .all(|g| g.image_url.starts_with(MOCK_ASSET_PREFIX)
                && g.original_url.starts_with(MOCK_ASSET_PREFIX)));

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn returns_zero_and_avoids_duplicates_when_closet_not_empty() {
        let (dir, store) = create_test_store();

        let first = seed_closet_if_empty(&store).await.unwrap();
        assert_eq!(first, 5);

        let second = seed_closet_if_empty(&store).await.unwrap();
        assert_eq!(second, 0);
        assert_eq!(store.list_garments().await.unwrap().len(), 5);

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
