pub mod gemini;
pub mod gemini_parse;
pub mod html_meta;
pub mod http;
pub mod mock_tools;
pub mod remove_bg;
pub mod serper;

use std::future::Future;
use std::pin::Pin;

use crate::models::garment::{Garment, GarmentCategory, Season};
use crate::models::outfit::{OutfitProposal, OutfitRequest};
use crate::models::search::FoundItem;

pub type ToolFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, ToolError>> + Send + 'a>>;

#[derive(Debug, Clone)]
pub struct ToolError {
    pub user_message: String,
    pub internal_detail: String,
}

impl ToolError {
    pub fn new(user_message: impl Into<String>, internal_detail: impl Into<String>) -> Self {
        Self {
            user_message: user_message.into(),
            internal_detail: internal_detail.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TaggedGarmentData {
    pub name: String,
    pub category: GarmentCategory,
    pub colors: Vec<String>,
    pub style_tags: Vec<String>,
    pub seasons: Vec<Season>,
}

pub trait BgRemover: Send + Sync {
    fn remove_background(
        &self,
        image_bytes: Vec<u8>,
        filename: String,
    ) -> ToolFuture<'_, Vec<u8>>;
}

pub trait VisionTagger: Send + Sync {
    fn tag_garment(
        &self,
        image_bytes: Vec<u8>,
        mime_type: String,
    ) -> ToolFuture<'_, TaggedGarmentData>;

    fn extract_search_query(
        &self,
        image_bytes: Vec<u8>,
        mime_type: String,
    ) -> ToolFuture<'_, String>;
}

pub trait WebScout: Send + Sync {
    fn search_shopping(&self, query: String) -> ToolFuture<'_, Vec<FoundItem>>;

    fn extract_from_link(&self, url: String) -> ToolFuture<'_, FoundItem>;
}

pub trait StylistLlm: Send + Sync {
    fn generate_outfits(
        &self,
        closet: Vec<Garment>,
        request: OutfitRequest,
        reference_bytes: Option<(Vec<u8>, String)>,
    ) -> ToolFuture<'_, Vec<OutfitProposal>>;
}
