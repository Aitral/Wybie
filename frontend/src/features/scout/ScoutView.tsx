import { ExternalLink, ImageUp, Plus, Search } from "lucide-react";
import { type ChangeEvent, useEffect, useRef, useState } from "react";
import { BrutalButton, EmptyState } from "../../components/ui/BrutalPrimitives";
import { GarmentArtwork } from "../../components/ui/GarmentArtwork";
import { ALLOWED_IMAGE_TYPES, MAX_UPLOAD_BYTES } from "../../constants";
import type { FoundItem, SearchMode } from "../../types/api";

interface ScoutViewProps {
  initialQuery: string;
  onSearchTextOrLink: (mode: "text" | "link", query: string) => Promise<FoundItem[]>;
  onSearchImage: (file: File) => Promise<FoundItem[]>;
  onSaveToCloset: (item: FoundItem) => Promise<void>;
}

const MODE_LABELS: readonly { id: SearchMode; label: string }[] = [
  { id: "text", label: "Por texto" },
  { id: "link", label: "Por link de tienda" },
  { id: "image", label: "Por imagen" },
];

export function ScoutView({
  initialQuery,
  onSearchTextOrLink,
  onSearchImage,
  onSaveToCloset,
}: ScoutViewProps) {
  const fileRef = useRef<HTMLInputElement | null>(null);
  const [mode, setMode] = useState<SearchMode>("text");
  const [query, setQuery] = useState<string>(initialQuery || "mocasines suela track negros");
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [loading, setLoading] = useState<boolean>(false);
  const [savingIdx, setSavingIdx] = useState<number | null>(null);
  const [statusBanner, setStatusBanner] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [results, setResults] = useState<FoundItem[]>([]);

  useEffect(() => {
    if (!initialQuery) return;
    setMode("text");
    setQuery(initialQuery);
    void executeTextOrLink("text", initialQuery);
  }, [initialQuery]);

  async function executeTextOrLink(activeMode: "text" | "link", text: string) {
    const trimmed = text.trim();
    if (!trimmed) {
      setErrorMsg("Ingresa un término o enlace para buscar.");
      return;
    }

    setLoading(true);
    setErrorMsg(null);
    setStatusBanner(`Nuestra IA está buscando "${trimmed}"...`);
    try {
      const items = await onSearchTextOrLink(activeMode, trimmed);
      setResults(items);
      setStatusBanner(`${items.length} coincidencias listas para tu clóset.`);
    } catch (err) {
      setStatusBanner(null);
      setErrorMsg(err instanceof Error ? err.message : "No se pudo completar la búsqueda.");
    } finally {
      setLoading(false);
    }
  }

  async function executeImageSearch() {
    if (!selectedFile) {
      setErrorMsg("Selecciona una imagen de referencia primero.");
      return;
    }

    setLoading(true);
    setErrorMsg(null);
    setStatusBanner("Nuestra IA está analizando tu imagen y buscando coincidencias...");
    try {
      const items = await onSearchImage(selectedFile);
      setResults(items);
      setStatusBanner(`${items.length} prendas similares encontradas.`);
    } catch (err) {
      setStatusBanner(null);
      setErrorMsg(err instanceof Error ? err.message : "No se pudo analizar la imagen.");
    } finally {
      setLoading(false);
    }
  }

  function handleModeChange(nextMode: SearchMode) {
    setMode(nextMode);
    setErrorMsg(null);
    if (nextMode === "link" && !query.startsWith("http")) {
      setQuery("https://tienda.wybie.example/producto/gabardina-sastre");
    }
    if (nextMode === "text" && query.startsWith("http")) {
      setQuery("mocasines suela track negros");
    }
  }

  function handleFilePick(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;

    if (file.size === 0 || file.size > MAX_UPLOAD_BYTES || !ALLOWED_IMAGE_TYPES.includes(file.type)) {
      setErrorMsg("Usa una imagen JPG, PNG o WEBP de máximo 8 MB.");
      return;
    }

    setErrorMsg(null);
    setSelectedFile(file);
  }

  async function handleSave(item: FoundItem, idx: number) {
    setSavingIdx(idx);
    try {
      await onSaveToCloset(item);
    } finally {
      setSavingIdx(null);
    }
  }

  return (
    <section data-enter className="space-y-6">
      <div className="border-b-2 border-[#0A0A0A] pb-5">
        <p className="font-mono-tech text-xs uppercase tracking-wider text-[#555552]">
          Búsqueda con IA · Enlace, texto o imagen
        </p>
        <h1 className="font-display text-3xl md:text-4xl uppercase mt-1 leading-none">
          Buscador de Prendas
        </h1>
      </div>

      <div className="brutal-card p-5 space-y-4">
        <div className="flex flex-wrap gap-2">
          {MODE_LABELS.map((tab) => (
            <button
              key={tab.id}
              type="button"
              onClick={() => handleModeChange(tab.id)}
              className={`brutal-btn px-4 py-2 font-mono-tech text-xs font-bold uppercase ${
                mode === tab.id
                  ? "bg-[#0047AB] text-[#FFFFFF]"
                  : "bg-[#F7F7F5] text-[#0A0A0A]"
              }`}
            >
              {tab.label}
            </button>
          ))}
        </div>

        {mode === "image" ? (
          <div className="flex flex-col sm:flex-row gap-3">
            <input
              ref={fileRef}
              type="file"
              accept="image/jpeg,image/png,image/webp"
              onChange={handleFilePick}
              className="hidden"
            />
            <BrutalButton
              variant="surface"
              className="flex-1 justify-start"
              onClick={() => fileRef.current?.click()}
            >
              <ImageUp className="w-4 h-4" />
              {selectedFile ? selectedFile.name : "Seleccionar foto de referencia"}
            </BrutalButton>
            <BrutalButton
              variant="ink"
              disabled={loading}
              onClick={() => void executeImageSearch()}
            >
              <Search className="w-4 h-4" />
              Buscar por imagen
            </BrutalButton>
          </div>
        ) : (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void executeTextOrLink(mode, query);
            }}
            className="flex flex-col sm:flex-row gap-3"
          >
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              aria-label="Término o enlace de búsqueda"
              placeholder={
                mode === "link"
                  ? "https://tienda.com/producto/..."
                  : "Ej. chamarra denim oversized azul..."
              }
              className="brutal-input flex-1 font-mono-tech text-sm"
            />
            <BrutalButton type="submit" variant="ink" disabled={loading}>
              <Search className="w-4 h-4" />
              Ejecutar búsqueda
            </BrutalButton>
          </form>
        )}

        <div className="min-h-[38px]" aria-live="polite">
          {errorMsg && (
            <div className="font-mono-tech text-xs font-bold px-3 py-2 bg-[#C92A2A] text-[#FFFFFF] brutal-border">
              {errorMsg}
            </div>
          )}
          {!errorMsg && statusBanner && (
            <div className="font-mono-tech text-xs font-bold px-3 py-2 bg-[#0A0A0A] text-[#FFFFFF] brutal-border">
              {statusBanner}
            </div>
          )}
        </div>
      </div>

      {results.length === 0 ? (
        <EmptyState
          title="Listo para rastrear prendas"
          description="Elige búsqueda por texto, pega un link de tienda o sube una foto para importar resultados directos al clóset."
        />
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-3 gap-5">
          {results.map((item, idx) => (
            <article key={`${item.product_url}-${idx}`} className="brutal-card brutal-card-interactive flex flex-col">
              <div className="drafting-grid border-b-2 border-[#0A0A0A] p-5 relative">
                {item.price && (
                  <span className="absolute top-2.5 right-2.5 font-mono-tech text-xs font-bold px-2 py-0.5 bg-[#0A0A0A] text-[#FFFFFF]">
                    {item.price}
                  </span>
                )}
                <GarmentArtwork
                  imageUrl={item.image_url}
                  name={item.title}
                  category={item.category_hint ?? "top"}
                />
              </div>
              <div className="p-4 flex-1 flex flex-col justify-between gap-3">
                <div>
                  <div className="font-mono-tech text-xs uppercase text-[#555552]">
                    {item.store}
                  </div>
                  <h2 className="font-display text-sm uppercase mt-0.5">{item.title}</h2>
                </div>
                <div className="grid grid-cols-2 gap-2">
                  <a
                    href={item.product_url}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="brutal-btn bg-[#F7F7F5] text-[#0A0A0A] px-2 py-2 font-mono-tech text-xs font-bold uppercase inline-flex items-center justify-center gap-1 no-underline"
                  >
                    <ExternalLink className="w-3.5 h-3.5" />
                    Tienda
                  </a>
                  <BrutalButton
                    variant="accent"
                    disabled={savingIdx === idx}
                    onClick={() => void handleSave(item, idx)}
                  >
                    <Plus className="w-3.5 h-3.5" />
                    Al clóset
                  </BrutalButton>
                </div>
              </div>
            </article>
          ))}
        </div>
      )}
    </section>
  );
}
