import type { GarmentCategory, Season } from "./types/api.ts";

const envVars = (import.meta as { env?: Record<string, string | undefined> }).env;
export const API_BASE_URL: string = (envVars?.VITE_API_BASE_URL ?? "")
  .trim()
  .replace(/\/+$/, "");

export const JOB_POLL_INTERVAL_MS = 1000;
export const JOB_POLL_MAX_ATTEMPTS = 45;
const MAX_UPLOAD_MB = 8;
export const MAX_UPLOAD_BYTES = MAX_UPLOAD_MB * 1024 * 1024;
export const MAX_GARMENT_NAME_LEN = 80;
export const TOAST_DURATION_MS = 2600;

export const ALLOWED_IMAGE_TYPES: readonly string[] = [
  "image/jpeg",
  "image/png",
  "image/webp",
];

/** Validates a garment name and returns a user-facing error or null. */
export function validateGarmentName(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed) {
    return "El nombre no puede estar vacío.";
  }
  if (trimmed.length > MAX_GARMENT_NAME_LEN) {
    return `Máximo ${MAX_GARMENT_NAME_LEN} caracteres.`;
  }
  return null;
}

/** Validates image size and MIME type before upload, returning an error or null. */
export function validateImageMeta(size: number, mimeType: string): string | null {
  if (size <= 0) {
    return "El archivo seleccionado está vacío.";
  }
  if (size > MAX_UPLOAD_BYTES) {
    return `La imagen supera el límite de ${MAX_UPLOAD_MB} MB.`;
  }
  if (!ALLOWED_IMAGE_TYPES.includes(mimeType)) {
    return "Usa formato JPG, PNG o WEBP.";
  }
  return null;
}

export const CATEGORY_LABELS: Record<GarmentCategory, string> = {
  top: "Tops",
  bottom: "Inferiores",
  outerwear: "Abrigos",
  shoes: "Calzado",
  dress: "Vestidos",
  accessory: "Accesorios",
};

export const SEASON_LABELS: Record<Season, string> = {
  primavera: "Primavera",
  verano: "Verano",
  otono: "Otoño",
  invierno: "Invierno",
};

export const OCCASIONS: readonly string[] = [
  "Oficina creativa",
  "Diario",
  "Noche",
  "Evento",
];

export const STYLES: readonly string[] = [
  "Editorial",
  "Minimalista",
  "Urbano",
  "Casual",
];
