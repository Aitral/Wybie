export type GarmentCategory =
  | "top"
  | "bottom"
  | "outerwear"
  | "shoes"
  | "dress"
  | "accessory";

export type Season = "primavera" | "verano" | "otono" | "invierno";

export interface Garment {
  id: string;
  name: string;
  image_url: string;
  original_url: string;
  category: GarmentCategory;
  colors: string[];
  style_tags: string[];
  seasons: Season[];
}

export interface CreateGarmentFromUrlRequest {
  image_url: string;
  title_hint?: string | null;
}

export interface UpdateGarmentRequest {
  name: string;
}

export type JobStatus = "queued" | "processing" | "completed" | "failed";

export interface JobAcceptedResponse {
  job_id: string;
}

export interface JobState<T = unknown> {
  id: string;
  status: JobStatus;
  step: string;
  progress: number;
  result: T | null;
  error: string | null;
}

export interface ApiErrorResponse {
  error: string;
}

export type SearchMode = "text" | "link" | "image";

export interface SearchRequest {
  mode: SearchMode;
  query: string;
}

export interface FoundItem {
  title: string;
  store: string;
  price: string | null;
  image_url: string;
  product_url: string;
  category_hint: GarmentCategory | null;
}

export interface OutfitRequest {
  anchor_garment_ids: string[];
  occasion: string;
  season: Season;
  style: string;
  reference_image_url?: string | null;
}

export interface OutfitProposal {
  id: string;
  title: string;
  garment_ids: string[];
  editorial_note: string;
  palette: string[];
  missing_piece_query: string | null;
}
