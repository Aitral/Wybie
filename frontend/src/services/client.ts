import { API_BASE_URL } from "../constants.ts";
import type {
  ApiErrorResponse, CreateGarmentFromUrlRequest, Garment,
  JobAcceptedResponse, JobState, OutfitProposal,
  OutfitRequest, SearchRequest, UpdateGarmentRequest,
} from "../types/api.ts";
import type { AuthResponse, AuthUser, LoginRequest, RegisterRequest } from "../types/auth.ts";

export const AUTH_TOKEN_STORAGE_KEY = "wybie_auth_token";
const ERR_NETWORK = "No se pudo conectar con el servidor de Wybie.";
const ERR_UNKNOWN = "Ocurrió un error inesperado al procesar la solicitud.";

let memoryAuthToken: string | null = null;

export interface HealthStatus { status: string; mock_mode: boolean; }
export interface ReferenceImageResponse { image_url: string; }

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

function getBrowserStorage(): Storage | null {
  if (typeof window !== "undefined" && window.localStorage) {
    return window.localStorage;
  }
  return null;
}

/** Returns the active auth token from memory or browser storage. */
export function getAuthToken(): string | null {
  if (memoryAuthToken) return memoryAuthToken;
  const storage = getBrowserStorage();
  if (!storage) return null;
  const stored = storage.getItem(AUTH_TOKEN_STORAGE_KEY);
  if (stored) {
    memoryAuthToken = stored;
  }
  return memoryAuthToken;
}

/** Persists or clears the active auth token in memory and browser storage. */
export function setAuthToken(token: string | null): void {
  const clean = token && token.trim().length > 0 ? token.trim() : null;
  memoryAuthToken = clean;
  const storage = getBrowserStorage();
  if (!storage) return;
  if (clean) {
    storage.setItem(AUTH_TOKEN_STORAGE_KEY, clean);
    return;
  }
  storage.removeItem(AUTH_TOKEN_STORAGE_KEY);
}

function buildAuthHeaders(extra?: Record<string, string>): Record<string, string> {
  const headers: Record<string, string> = { ...extra };
  const token = getAuthToken();
  if (token) {
    headers.Authorization = `Bearer ${token}`;
  }
  return headers;
}

async function performFetch(path: string, init?: RequestInit): Promise<Response> {
  const extraHeaders = init?.headers as Record<string, string> | undefined;
  const headers = buildAuthHeaders(extraHeaders);
  try {
    return await fetch(`${API_BASE_URL}${path}`, {
      ...init,
      headers: Object.keys(headers).length > 0 ? headers : undefined,
    });
  } catch {
    throw new Error(ERR_NETWORK);
  }
}

async function requestJson<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await performFetch(path, init);
  return parseJsonOrThrow<T>(response);
}

async function requestVoid(path: string, init?: RequestInit): Promise<void> {
  const response = await performFetch(path, init);
  if (!response.ok) {
    await parseJsonOrThrow<unknown>(response);
  }
}

function sendJson<T>(path: string, method: "POST" | "PATCH", payload: unknown): Promise<T> {
  return requestJson<T>(path, {
    method,
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
}

function uploadMultipart<T>(path: string, file: File): Promise<T> {
  const form = new FormData();
  form.append("file", file);
  return requestJson<T>(path, { method: "POST", body: form });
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

export function registerApi(payload: RegisterRequest): Promise<AuthResponse> {
  return sendJson<AuthResponse>("/api/auth/register", "POST", payload);
}

export function loginApi(payload: LoginRequest): Promise<AuthResponse> {
  return sendJson<AuthResponse>("/api/auth/login", "POST", payload);
}

export function fetchMeApi(): Promise<AuthUser> {
  return requestJson<AuthUser>("/api/auth/me");
}

export function logoutApi(): Promise<void> {
  return requestVoid("/api/auth/logout", { method: "POST" });
}

export function fetchGarments(): Promise<Garment[]> {
  return requestJson<Garment[]>("/api/garments");
}

export function uploadGarmentFile(file: File): Promise<JobAcceptedResponse> {
  return uploadMultipart<JobAcceptedResponse>("/api/garments/upload", file);
}

export function importGarmentFromUrl(payload: CreateGarmentFromUrlRequest): Promise<JobAcceptedResponse> {
  return sendJson<JobAcceptedResponse>("/api/garments/from-url", "POST", payload);
}

export function renameGarment(id: string, payload: UpdateGarmentRequest): Promise<Garment> {
  return sendJson<Garment>(`/api/garments/${encodeURIComponent(id)}`, "PATCH", payload);
}

export function deleteGarmentApi(id: string): Promise<void> {
  return requestVoid(`/api/garments/${encodeURIComponent(id)}`, { method: "DELETE" });
}

export function searchGarmentsTextOrLink(payload: SearchRequest): Promise<JobAcceptedResponse> {
  return sendJson<JobAcceptedResponse>("/api/search", "POST", payload);
}

export function searchGarmentsByImage(file: File): Promise<JobAcceptedResponse> {
  return uploadMultipart<JobAcceptedResponse>("/api/search", file);
}

export function uploadOutfitReference(file: File): Promise<ReferenceImageResponse> {
  return uploadMultipart<ReferenceImageResponse>("/api/outfits/reference", file);
}

export function generateOutfitsApi(payload: OutfitRequest): Promise<JobAcceptedResponse> {
  return sendJson<JobAcceptedResponse>("/api/outfits/generate", "POST", payload);
}

export function fetchOutfits(): Promise<OutfitProposal[]> {
  return requestJson<OutfitProposal[]>("/api/outfits");
}

export function fetchJobState<T>(jobId: string): Promise<JobState<T>> {
  return requestJson<JobState<T>>(`/api/jobs/${encodeURIComponent(jobId)}`);
}
