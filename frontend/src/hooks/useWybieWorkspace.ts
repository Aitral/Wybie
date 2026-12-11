import { useEffect, useState } from "react";
import { TOAST_DURATION_MS } from "../constants.ts";
import {
  checkHealth, deleteGarmentApi, fetchGarments, fetchOutfits,
  generateOutfitsApi, importGarmentFromUrl, renameGarment,
  searchGarmentsByImage, searchGarmentsTextOrLink,
  uploadGarmentFile, uploadOutfitReference,
} from "../services/client.ts";
import {
  buildDemoOutfits, buildDemoSearchResults, DEMO_INITIAL_GARMENTS,
} from "../services/demoData.ts";
import { pollJob } from "../services/jobs.ts";
import type { FoundItem, Garment, OutfitProposal, OutfitRequest } from "../types/api.ts";

const ERR_BOOTSTRAP = "No se pudo cargar tu clóset desde el servidor.";
const ERR_DELETE = "No se pudo eliminar la prenda del clóset.";
const ERR_SAVE_SCOUT = "No se pudo guardar la prenda en tu clóset.";

const INITIAL_OUTFIT_REQUEST: OutfitRequest = {
  anchor_garment_ids: ["g_01"], occasion: "Oficina creativa", season: "otono", style: "Editorial",
};

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

function buildScoutFallbackGarment(item: FoundItem): Garment {
  return {
    id: `g_scout_${Date.now()}`,
    name: item.title,
    image_url: item.image_url,
    original_url: item.image_url,
    category: item.category_hint ?? "top",
    colors: ["negro"],
    style_tags: [item.store.toLowerCase(), "tienda"],
    seasons: ["primavera", "otono"],
  };
}

export function useWybieWorkspace() {
  const [backendOnline, setBackendOnline] = useState<boolean>(false);
  const [garments, setGarments] = useState<Garment[]>(DEMO_INITIAL_GARMENTS);
  const [outfits, setOutfits] = useState<OutfitProposal[]>(() =>
    buildDemoOutfits(DEMO_INITIAL_GARMENTS, INITIAL_OUTFIT_REQUEST),
  );
  const [toast, setToast] = useState<string | null>(null);

  function notify(message: string) {
    setToast(message);
    window.setTimeout(() => setToast(null), TOAST_DURATION_MS);
  }

  useEffect(() => {
    let active = true;
    async function bootstrap() {
      try {
        const health = await checkHealth();
        if (!active || !health) return;

        const [remoteGarments, remoteOutfits] = await Promise.all([fetchGarments(), fetchOutfits()]);
        if (!active) return;
        setBackendOnline(true);
        setGarments(remoteGarments);
        setOutfits(remoteOutfits);
      } catch (err) {
        if (!active) return;
        notify(err instanceof Error ? err.message : ERR_BOOTSTRAP);
      }
    }
    void bootstrap();
    return () => { active = false; };
  }, []);

  async function handleUploadFile(
    file: File,
    onProgress: (step: string, progress: number) => void,
  ): Promise<Garment> {
    if (!backendOnline) {
      return processLocalUpload(file.name.replace(/\.[^.]+$/, ""), onProgress);
    }
    const { job_id } = await uploadGarmentFile(file);
    const garment = await pollJob<Garment>(job_id, (state) => onProgress(state.step, state.progress));
    setGarments((prev) => [garment, ...prev]);
    notify(`"${garment.name}" agregada al clóset`);
    return garment;
  }

  async function processLocalUpload(
    name: string,
    onProgress: (step: string, progress: number) => void,
  ): Promise<Garment> {
    onProgress("Validando imagen de la prenda...", 25);
    await sleep(350);
    onProgress("Quitando fondo automáticamente...", 60);
    await sleep(400);
    onProgress("Clasificando categoría y estilo...", 88);
    await sleep(350);

    const created: Garment = {
      id: `g_local_${Date.now()}`,
      name: name || "Trench coat estructurado",
      image_url: "demo://outerwear",
      original_url: "demo://outerwear",
      category: "outerwear",
      colors: ["azul klein"],
      style_tags: ["editorial", "nuevo"],
      seasons: ["otono", "primavera"],
    };
    setGarments((prev) => [created, ...prev]);
    notify(`"${created.name}" agregada a tu clóset`);
    return created;
  }

  async function handleRename(id: string, nextName: string) {
    const updated = backendOnline ? await renameGarment(id, { name: nextName }) : null;
    setGarments((prev) => prev.map((g) => (g.id !== id ? g : updated ?? { ...g, name: nextName })));
    notify("Nombre de prenda actualizado");
  }

  async function handleDelete(id: string) {
    try {
      if (backendOnline) await deleteGarmentApi(id);
      setGarments((prev) => prev.filter((g) => g.id !== id));
      notify("Prenda eliminada del clóset");
    } catch (err) {
      notify(err instanceof Error ? err.message : ERR_DELETE);
    }
  }

  async function handleSearchTextOrLink(mode: "text" | "link", query: string): Promise<FoundItem[]> {
    if (!backendOnline) {
      await sleep(350);
      return buildDemoSearchResults(mode, query);
    }
    const { job_id } = await searchGarmentsTextOrLink({ mode, query });
    return pollJob<FoundItem[]>(job_id);
  }

  async function handleSearchImage(file: File): Promise<FoundItem[]> {
    if (!backendOnline) {
      await sleep(450);
      return buildDemoSearchResults("image", file.name);
    }
    const { job_id } = await searchGarmentsByImage(file);
    return pollJob<FoundItem[]>(job_id);
  }

  async function handleSaveScoutItem(item: FoundItem) {
    try {
      if (!backendOnline) {
        setGarments((prev) => [buildScoutFallbackGarment(item), ...prev]);
        notify(`"${item.title}" guardada en tu clóset`);
        return;
      }
      const { job_id } = await importGarmentFromUrl({ image_url: item.image_url, title_hint: item.title });
      const imported = await pollJob<Garment>(job_id);
      setGarments((prev) => [imported, ...prev]);
      notify(`"${item.title}" guardada en tu clóset`);
    } catch (err) {
      notify(err instanceof Error ? err.message : ERR_SAVE_SCOUT);
    }
  }

  async function handleUploadReference(file: File): Promise<string> {
    if (!backendOnline) return `demo://ref/${file.name}`;
    const { image_url } = await uploadOutfitReference(file);
    return image_url;
  }

  async function handleGenerateOutfits(request: OutfitRequest): Promise<OutfitProposal[]> {
    if (!backendOnline) {
      await sleep(450);
      const generated = buildDemoOutfits(garments, request);
      setOutfits(generated);
      notify("Lookbook generado con tus prendas");
      return generated;
    }
    const { job_id } = await generateOutfitsApi(request);
    const generated = await pollJob<OutfitProposal[]>(job_id);
    setOutfits(generated);
    notify("Lookbook generado por nuestra IA");
    return generated;
  }

  return {
    backendOnline, garments, outfits, toast,
    handleUploadFile, handleRename, handleDelete,
    handleSearchTextOrLink, handleSearchImage, handleSaveScoutItem,
    handleUploadReference, handleGenerateOutfits,
  };
}
