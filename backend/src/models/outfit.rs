use serde::{Deserialize, Serialize};

use crate::models::garment::Season;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutfitRequest {
    pub anchor_garment_ids: Vec<String>,
    pub occasion: String,
    pub season: Season,
    pub style: String,
    pub reference_image_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutfitProposal {
    pub id: String,
    pub title: String,
    pub garment_ids: Vec<String>,
    pub editorial_note: String,
    pub palette: Vec<String>,
    pub missing_piece_query: Option<String>,
}
