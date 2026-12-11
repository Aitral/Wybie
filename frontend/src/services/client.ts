import { API_BASE_URL } from "../constants.ts";
import type {
  ApiErrorResponse,
  CreateGarmentFromUrlRequest,
  Garment,
  JobAcceptedResponse,
  JobState,
  OutfitProposal,
  OutfitRequest,
  SearchRequest,
  UpdateGarmentRequest,
} from "../types/api.ts";

const ERR_NETWORK = "No se pudo conectar con el servidor de Wybie.";
const ERR_UNKNOWN = "Ocurrió un error inesperado al procesar la solicitud.";

export interface HealthStatus {
  status: string;
  mock_mode: boolean;
}

export interface ReferenceImageResponse {
  image_url: string;
}

async function parseJsonOrThrow<T>(response: Response): Promise<T> {
  if (response.ok) {
    return (await response.json()) as T;
  }

  let message = ERR_UNKNOWN;
  try {
    const body = (await response.json()) as Partial<ApiErrorResponse>;
    if (typeof body.error === "string" && body.error.trim().length > 0) {
      message = body.error;
    }
  } catch {
    message = ERR_UNKNOWN;
  }
  throw new Error(message);
}

async function requestJson<T>(path: string, init?: RequestInit): Promise<T> {
  try {
    const response = await fetch(`${API_BASE_URL}${path}`, init);
    return await parseJsonOrThrow<T>(response);
  } catch (err) {
    if (err instanceof Error && err.message !== "Failed to fetch") {
      throw err;
    }
    throw new Error(ERR_NETWORK);
  }
}

export function resolveAssetUrl(pathOrUrl: string): string {
  if (pathOrUrl.startsWith("http://") || pathOrUrl.startsWith("https://")) {
    return pathOrUrl;
  }
  if (pathOrUrl.startsWith("/")) {
    return `${API_BASE_URL}${pathOrUrl}`;
  }
  return pathOrUrl;
}

export async function checkHealth(): Promise<HealthStatus | null> {
  try {
    const response = await fetch(`${API_BASE_URL}/api/health`);
    if (!response.ok) return null;
    return (await response.json()) as HealthStatus;
  } catch {
    return null;
  }
}

export function fetchGarments(): Promise<Garment[]> {
  return requestJson<Garment[]>("/api/garments");
}

export function uploadGarmentFile(file: File): Promise<JobAcceptedResponse> {
  const form = new FormData();
  form.append("file", file);
  return requestJson<JobAcceptedResponse>("/api/garments/upload", {
    method: "POST",
    body: form,
  });
}

export function importGarmentFromUrl(
  payload: CreateGarmentFromUrlRequest,
): Promise<JobAcceptedResponse> {
  return requestJson<JobAcceptedResponse>("/api/garments/from-url", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
}

export function renameGarment(
  id: string,
  payload: UpdateGarmentRequest,
): Promise<Garment> {
  return requestJson<Garment>(`/api/garments/${encodeURIComponent(id)}`, {
    method: "PATCH",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
}

export async function deleteGarmentApi(id: string): Promise<void> {
  let response: Response;
  try {
    response = await fetch(`${API_BASE_URL}/api/garments/${encodeURIComponent(id)}`, {
      method: "DELETE",
    });
  } catch {
    throw new Error(ERR_NETWORK);
  }
  if (!response.ok) {
    await parseJsonOrThrow<unknown>(response);
  }
}

export function searchGarmentsTextOrLink(
  payload: SearchRequest,
): Promise<JobAcceptedResponse> {
  return requestJson<JobAcceptedResponse>("/api/search", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
}

export function searchGarmentsByImage(file: File): Promise<JobAcceptedResponse> {
  const form = new FormData();
  form.append("file", file);
  return requestJson<JobAcceptedResponse>("/api/search", {
    method: "POST",
    body: form,
  });
}

export function uploadOutfitReference(file: File): Promise<ReferenceImageResponse> {
  const form = new FormData();
  form.append("file", file);
  return requestJson<ReferenceImageResponse>("/api/outfits/reference", {
    method: "POST",
    body: form,
  });
}

export function generateOutfitsApi(
  payload: OutfitRequest,
): Promise<JobAcceptedResponse> {
  return requestJson<JobAcceptedResponse>("/api/outfits/generate", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
}

export function fetchOutfits(): Promise<OutfitProposal[]> {
  return requestJson<OutfitProposal[]>("/api/outfits");
}

export function fetchJobState<T>(jobId: string): Promise<JobState<T>> {
  return requestJson<JobState<T>>(`/api/jobs/${encodeURIComponent(jobId)}`);
}
