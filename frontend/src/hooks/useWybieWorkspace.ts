import { useEffect, useState } from "react";
import { TOAST_DURATION_MS } from "../constants.ts";
import {
  deleteGarmentApi, fetchGarments, fetchMeApi, fetchOutfits, generateOutfitsApi,
  getAuthToken, importGarmentFromUrl, loginApi, logoutApi, registerApi, renameGarment,
  searchGarmentsByImage, searchGarmentsTextOrLink, setAuthToken, uploadGarmentFile, uploadOutfitReference,
} from "../services/client.ts";
import { pollJob } from "../services/jobs.ts";
import type { FoundItem, Garment, OutfitProposal, OutfitRequest } from "../types/api.ts";
import type { AuthResponse, AuthUser, LoginRequest, RegisterRequest } from "../types/auth.ts";

export type ActiveView = "landing" | "auth" | "closet" | "upload" | "scout" | "outfits";

const PROTECTED_VIEWS: readonly ActiveView[] = ["closet", "upload", "scout", "outfits"];
const ERR_AUTH = "No se pudo completar la autenticación.";
const ERR_BOOTSTRAP = "No se pudo cargar tu clóset desde el servidor.";
const ERR_DELETE = "No se pudo eliminar la prenda del clóset.";
const ERR_SAVE_SCOUT = "No se pudo guardar la prenda en tu clóset.";

export function useWybieWorkspace() {
  const [user, setUser] = useState<AuthUser | null>(null);
  const [authReady, setAuthReady] = useState<boolean>(false);
  const [authPending, setAuthPending] = useState<boolean>(false);
  const [authError, setAuthError] = useState<string | null>(null);
  const [activeView, setActiveView] = useState<ActiveView>("landing");
  const [pendingView, setPendingView] = useState<ActiveView | null>(null);
  const [garments, setGarments] = useState<Garment[]>([]);
  const [outfits, setOutfits] = useState<OutfitProposal[]>([]);
  const [searchResults, setSearchResults] = useState<FoundItem[]>([]);
  const [toast, setToast] = useState<string | null>(null);

  function notify(message: string) {
    setToast(message);
    window.setTimeout(() => setToast(null), TOAST_DURATION_MS);
  }

  function openView(view: ActiveView) {
    setActiveView(view);
    window.scrollTo({ top: 0, behavior: "auto" });
  }

  function resetSessionState(nextView?: ActiveView) {
    setAuthToken(null);
    setUser(null);
    setGarments([]);
    setOutfits([]);
    setSearchResults([]);
    setPendingView(null);
    setAuthError(null);
    if (nextView) openView(nextView);
  }

  async function refreshClosetAndOutfits() {
    try {
      const [remoteGarments, remoteOutfits] = await Promise.all([fetchGarments(), fetchOutfits()]);
      setGarments(remoteGarments);
      setOutfits(remoteOutfits);
    } catch (loadErr) {
      notify(loadErr instanceof Error ? loadErr.message : ERR_BOOTSTRAP);
    }
  }

  useEffect(() => {
    let active = true;
    async function restoreSession() {
      if (!getAuthToken()) {
        if (active) setAuthReady(true);
        return;
      }
      try {
        const currentUser = await fetchMeApi();
        if (!active) return;
        setUser(currentUser);
        await refreshClosetAndOutfits();
      } catch (err) {
        if (!active) return;
        console.warn("Sesión expirada o no válida:", err);
        resetSessionState();
      } finally {
        if (active) setAuthReady(true);
      }
    }
    void restoreSession();
    return () => { active = false; };
  }, []);

  function navigateTo(view: ActiveView) {
    if (PROTECTED_VIEWS.includes(view) && !user) {
      setPendingView(view);
      setAuthError(null);
      openView("auth");
      return;
    }
    if (view !== "auth") setPendingView(null);
    openView(view);
  }

  async function completeAuth(action: () => Promise<AuthResponse>, welcomeMsg: string) {
    setAuthPending(true);
    setAuthError(null);
    try {
      const response = await action();
      setAuthToken(response.token);
      setUser(response.user);
      await refreshClosetAndOutfits();
      openView(pendingView ?? "closet");
      setPendingView(null);
      notify(welcomeMsg);
    } catch (err) {
      setAuthError(err instanceof Error ? err.message : ERR_AUTH);
    } finally {
      setAuthPending(false);
    }
  }

  function clearAuthError() { setAuthError(null); }

  const handleLogin = (payload: LoginRequest) => completeAuth(() => loginApi(payload), "Sesión iniciada en Wybie");
  const handleRegister = (payload: RegisterRequest) => completeAuth(() => registerApi(payload), "Cuenta creada en Wybie");

  async function handleLogout() {
    try {
      await logoutApi();
    } catch (err) {
      console.warn("No se pudo cerrar sesión en el servidor:", err);
    }
    resetSessionState("landing");
    notify("Sesión cerrada");
  }

  async function handleUploadFile(
    file: File,
    onProgress: (step: string, progress: number) => void,
  ): Promise<Garment> {
    const { job_id } = await uploadGarmentFile(file);
    const garment = await pollJob<Garment>(job_id, (state) => onProgress(state.step, state.progress));
    setGarments((prev) => [garment, ...prev]);
    notify(`"${garment.name}" agregada al clóset`);
    return garment;
  }

  async function handleRename(id: string, nextName: string) {
    const updated = await renameGarment(id, { name: nextName });
    setGarments((prev) => prev.map((g) => (g.id !== id ? g : updated)));
    notify("Nombre de prenda actualizado");
  }

  async function handleDelete(id: string) {
    try {
      await deleteGarmentApi(id);
      setGarments((prev) => prev.filter((g) => g.id !== id));
      notify("Prenda eliminada del clóset");
    } catch (err) {
      notify(err instanceof Error ? err.message : ERR_DELETE);
    }
  }

  async function runSearch(startJob: () => Promise<{ job_id: string }>): Promise<FoundItem[]> {
    const { job_id } = await startJob();
    const items = await pollJob<FoundItem[]>(job_id);
    setSearchResults(items);
    return items;
  }

  const handleSearchTextOrLink = (mode: "text" | "link", query: string) => runSearch(() => searchGarmentsTextOrLink({ mode, query }));
  const handleSearchImage = (file: File) => runSearch(() => searchGarmentsByImage(file));

  async function handleSaveScoutItem(item: FoundItem) {
    try {
      const { job_id } = await importGarmentFromUrl({ image_url: item.image_url, title_hint: item.title });
      const imported = await pollJob<Garment>(job_id);
      setGarments((prev) => [imported, ...prev]);
      notify(`"${item.title}" guardada en tu clóset`);
    } catch (err) {
      notify(err instanceof Error ? err.message : ERR_SAVE_SCOUT);
    }
  }

  const handleUploadReference = async (file: File): Promise<string> => (await uploadOutfitReference(file)).image_url;

  async function handleGenerateOutfits(request: OutfitRequest): Promise<OutfitProposal[]> {
    const { job_id } = await generateOutfitsApi(request);
    const generated = await pollJob<OutfitProposal[]>(job_id);
    setOutfits(generated);
    notify("Lookbook generado por nuestra IA");
    return generated;
  }

  return {
    user, authReady, authPending, authError, activeView, pendingView,
    garments, outfits, searchResults, toast, navigateTo, clearAuthError,
    handleLogin, handleRegister, handleLogout, refreshClosetAndOutfits,
    handleUploadFile, handleRename, handleDelete,
    handleSearchTextOrLink, handleSearchImage, handleSaveScoutItem,
    handleUploadReference, handleGenerateOutfits,
  };
}
