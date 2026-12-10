use serde::{Deserialize, Serialize};

use crate::models::garment::GarmentCategory;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SearchMode {
    Text,
    Link,
    Image,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchRequest {
    pub mode: SearchMode,
    pub query: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FoundItem {
    pub title: String,
    pub store: String,
    pub price: Option<String>,
    pub image_url: String,
    pub product_url: String,
    pub category_hint: Option<GarmentCategory>,
}
