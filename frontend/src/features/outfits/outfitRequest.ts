import type { OutfitRequest, Season } from "../../types/api.ts";

export const MAX_FREE_PROMPT_LEN = 280;
export const DEFAULT_FREE_STYLE = "Libre";
export const DEFAULT_IMAGE_OCCASION = "Inspirado en imagen de referencia";
export const DEFAULT_IMAGE_STYLE = "Referencia visual";
export const SEASONS_LIST: readonly Season[] = ["primavera", "verano", "otono", "invierno"];

export type OutfitInputMode = "text" | "image";

export interface BuildOutfitRequestInput {
  mode: OutfitInputMode;
  freePrompt: string;
  referenceUrl: string | null;
  useQuickControls: boolean;
  occasion: string;
  season: Season;
  style: string;
  anchorIds: string[];
}

export type BuildOutfitRequestResult =
  | { ok: true; request: OutfitRequest }
  | { ok: false; error: string };

const SEASON_KEYWORDS: readonly { season: Season; terms: readonly string[] }[] = [
  { season: "verano", terms: ["verano", "calor", "playa", "soleado"] },
  { season: "invierno", terms: ["invierno", "frío", "frio", "fría", "fria", "nieve", "abrigo"] },
  { season: "primavera", terms: ["primavera", "fresco", "flores"] },
  { season: "otono", terms: ["otoño", "otono", "lluvia", "entretiempo"] },
];

/** Infers a garment season from free Spanish prompt keywords, falling back to `fallback`. */
export function inferSeasonFromText(text: string, fallback: Season): Season {
  const normalized = text.trim().toLowerCase();
  if (!normalized) {
    return fallback;
  }

  for (const entry of SEASON_KEYWORDS) {
    if (entry.terms.some((term) => normalized.includes(term))) {
      return entry.season;
    }
  }

  return fallback;
}

/** Validates and builds the OutfitRequest payload supporting free text, reference image, or quick buttons. */
export function buildOutfitRequest(input: BuildOutfitRequestInput): BuildOutfitRequestResult {
  const trimmed = input.freePrompt.trim();
  if (trimmed.length > MAX_FREE_PROMPT_LEN) {
    return { ok: false, error: `Describe tu look en máximo ${MAX_FREE_PROMPT_LEN} caracteres.` };
  }

  if (input.mode === "image") {
    return buildImageModeRequest(input, trimmed);
  }
  return buildTextModeRequest(input, trimmed);
}

function buildTextModeRequest(input: BuildOutfitRequestInput, trimmed: string): BuildOutfitRequestResult {
  if (trimmed) {
    return {
      ok: true,
      request: {
        anchor_garment_ids: input.anchorIds,
        occasion: trimmed,
        season: input.useQuickControls ? input.season : inferSeasonFromText(trimmed, input.season),
        style: input.useQuickControls ? input.style : DEFAULT_FREE_STYLE,
        reference_image_url: input.referenceUrl,
      },
    };
  }

  if (!input.useQuickControls && !input.referenceUrl) {
    return {
      ok: false,
      error: "Escribe el outfit que buscas, sube una imagen o abre los botones rápidos.",
    };
  }

  return {
    ok: true,
    request: {
      anchor_garment_ids: input.anchorIds,
      occasion: input.occasion,
      season: input.season,
      style: input.style,
      reference_image_url: input.referenceUrl,
    },
  };
}

function buildImageModeRequest(input: BuildOutfitRequestInput, trimmed: string): BuildOutfitRequestResult {
  if (input.referenceUrl) {
    const occasion = trimmed || (input.useQuickControls ? input.occasion : DEFAULT_IMAGE_OCCASION);
    const style = input.useQuickControls ? input.style : DEFAULT_IMAGE_STYLE;
    const season = input.useQuickControls || !trimmed ? input.season : inferSeasonFromText(trimmed, input.season);
    return {
      ok: true,
      request: {
        anchor_garment_ids: input.anchorIds,
        occasion,
        season,
        style,
        reference_image_url: input.referenceUrl,
      },
    };
  }

  if (!input.useQuickControls) {
    return { ok: false, error: "Sube una imagen de inspiración o usa los botones rápidos." };
  }

  return {
    ok: true,
    request: {
      anchor_garment_ids: input.anchorIds,
      occasion: trimmed || input.occasion,
      season: input.season,
      style: input.style,
      reference_image_url: null,
    },
  };
}
