use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GarmentCategory {
    Top,
    Bottom,
    Outerwear,
    Shoes,
    Dress,
    Accessory,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Season {
    Primavera,
    Verano,
    Otono,
    Invierno,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Garment {
    pub id: String,
    pub name: String,
    pub image_url: String,
    pub original_url: String,
    pub category: GarmentCategory,
    pub colors: Vec<String>,
    pub style_tags: Vec<String>,
    pub seasons: Vec<Season>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateGarmentFromUrlRequest {
    pub image_url: String,
    pub title_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateGarmentRequest {
    pub name: String,
}
