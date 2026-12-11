import { ImageUp, SlidersHorizontal, Sparkles, Type } from "lucide-react";
import { type ChangeEvent, useRef, useState } from "react";
import { BrutalButton, EmptyState } from "../../components/ui/BrutalPrimitives";
import { ALLOWED_IMAGE_TYPES, MAX_UPLOAD_BYTES, OCCASIONS, STYLES } from "../../constants";
import { resolveAssetUrl } from "../../services/client";
import type { Garment, OutfitProposal, OutfitRequest, Season } from "../../types/api";
import { OutfitProposalCard } from "./OutfitProposalCard";
import { OutfitQuickControls } from "./OutfitQuickControls";
import {
  buildOutfitRequest,
  MAX_FREE_PROMPT_LEN,
  type OutfitInputMode,
} from "./outfitRequest";

interface OutfitsViewProps {
  garments: Garment[];
  outfits: OutfitProposal[];
  initialAnchorId: string | null;
  onGenerateOutfits: (request: OutfitRequest) => Promise<OutfitProposal[]>;
  onUploadReference: (file: File) => Promise<string>;
  onJumpToScout: (query: string) => void;
}

const MIN_CLOSET_GARMENTS = 2;

export function OutfitsView({
  garments,
  outfits,
  initialAnchorId,
  onGenerateOutfits,
  onUploadReference,
  onJumpToScout,
}: OutfitsViewProps) {
  const refInput = useRef<HTMLInputElement | null>(null);
  const [inputMode, setInputMode] = useState<OutfitInputMode>("text");
  const [freePrompt, setFreePrompt] = useState<string>("");
  const [referenceUrl, setReferenceUrl] = useState<string | null>(null);
  const [showQuickControls, setShowQuickControls] = useState<boolean>(Boolean(initialAnchorId));
  const [occasion, setOccasion] = useState<string>(OCCASIONS[0]);
  const [season, setSeason] = useState<Season>("otono");
  const [style, setStyle] = useState<string>(STYLES[0]);
  const [anchorIds, setAnchorIds] = useState<string[]>(initialAnchorId ? [initialAnchorId] : []);
  const [uploadingRef, setUploadingRef] = useState<boolean>(false);
  const [loading, setLoading] = useState<boolean>(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  function toggleAnchor(id: string) {
    setAnchorIds((prev) => {
      if (prev.includes(id)) return prev.filter((item) => item !== id);
      if (prev.length >= 2) return [prev[1], id];
      return [...prev, id];
    });
  }

  async function handleReferencePick(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;

    if (file.size === 0 || file.size > MAX_UPLOAD_BYTES || !ALLOWED_IMAGE_TYPES.includes(file.type)) {
      setErrorMsg("Usa una foto de inspiración JPG, PNG o WEBP de máximo 8 MB.");
      return;
    }

    setUploadingRef(true);
    setErrorMsg(null);
    try {
      const url = await onUploadReference(file);
      setReferenceUrl(url);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : "No se pudo subir la imagen.");
    } finally {
      setUploadingRef(false);
    }
  }

  async function handleGenerate() {
    if (garments.length < MIN_CLOSET_GARMENTS) {
      setErrorMsg("Necesitas al menos 2 prendas en tu clóset para generar un lookbook.");
      return;
    }

    const built = buildOutfitRequest({
      mode: inputMode,
      freePrompt,
      referenceUrl,
      useQuickControls: showQuickControls,
      occasion,
      season,
      style,
      anchorIds,
    });
    if (!built.ok) {
      setErrorMsg(built.error);
      return;
    }

    setLoading(true);
    setErrorMsg(null);
    try {
      await onGenerateOutfits(built.request);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : "No se pudo generar el lookbook.");
    } finally {
      setLoading(false);
    }
  }

  return (
    <section data-enter className="space-y-6">
      <div className="border-b-2 border-[#0A0A0A] pb-5">
        <p className="font-mono-tech text-xs uppercase tracking-wider text-[#555552]">
          Nuestra IA · Lookbook sobre tu inventario real
        </p>
        <h1 className="font-display text-3xl md:text-4xl uppercase mt-1 leading-none">
          Estudio de Outfits
        </h1>
      </div>

      <div className="brutal-card p-5 space-y-5">
        <div className="grid grid-cols-2 gap-2">
          <button
            type="button"
            onClick={() => { setInputMode("text"); setErrorMsg(null); }}
            className={`brutal-btn min-h-[44px] px-4 py-2 font-mono-tech text-xs font-bold uppercase flex items-center justify-center gap-2 ${
              inputMode === "text" ? "bg-[#0047AB] text-[#FFFFFF]" : "bg-[#F7F7F5] text-[#0A0A0A]"
            }`}
          >
            <Type className="w-4 h-4" />
            Por texto libre
          </button>
          <button
            type="button"
            onClick={() => { setInputMode("image"); setErrorMsg(null); }}
            className={`brutal-btn min-h-[44px] px-4 py-2 font-mono-tech text-xs font-bold uppercase flex items-center justify-center gap-2 ${
              inputMode === "image" ? "bg-[#0047AB] text-[#FFFFFF]" : "bg-[#F7F7F5] text-[#0A0A0A]"
            }`}
          >
            <ImageUp className="w-4 h-4" />
            Por imagen
          </button>
        </div>

        <input
          ref={refInput}
          type="file"
          accept="image/jpeg,image/png,image/webp"
          onChange={(e) => void handleReferencePick(e)}
          className="hidden"
        />

        {inputMode === "text" ? (
          <div className="space-y-2">
            <label htmlFor="outfit-free-prompt" className="block font-mono-tech text-xs font-bold uppercase">
              Describe el outfit o plan que tienes en mente
            </label>
            <textarea
              id="outfit-free-prompt"
              rows={3}
              value={freePrompt}
              maxLength={MAX_FREE_PROMPT_LEN}
              onChange={(e) => setFreePrompt(e.target.value)}
              placeholder="Ej. Cena minimalista en noche fresca de otoño, quiero usar algo cómodo con tonos neutros..."
              className="w-full p-3 bg-[#FFFFFF] brutal-border font-mono-tech text-xs sm:text-sm focus:outline-none focus:ring-2 focus:ring-[#0047AB]"
            />
            <div className="flex items-center justify-between font-mono-tech text-[11px] text-[#555552]">
              <span>Escribe con tus propias palabras; nuestra IA arma opciones con tu clóset.</span>
              <div className="flex items-center gap-3 shrink-0">
                {freePrompt.length > 0 && (
                  <button
                    type="button"
                    onClick={() => setFreePrompt("")}
                    className="font-bold uppercase text-[#C92A2A] cursor-pointer"
                  >
                    Limpiar
                  </button>
                )}
                <span className="tabular-nums">{freePrompt.length}/{MAX_FREE_PROMPT_LEN}</span>
              </div>
            </div>
          </div>
        ) : (
          <div className="space-y-4">
            <div className="drafting-grid brutal-border p-4 flex flex-col sm:flex-row sm:items-center justify-between gap-4">
              {referenceUrl ? (
                <div className="flex items-center gap-4">
                  <img
                    src={resolveAssetUrl(referenceUrl)}
                    alt="Imagen de inspiración cargada"
                    className="w-20 h-20 object-cover bg-[#FFFFFF] brutal-border shrink-0"
                  />
                  <div className="space-y-1">
                    <div className="font-mono-tech text-xs font-bold uppercase text-[#0047AB]">
                      Imagen de inspiración lista
                    </div>
                    <p className="font-mono-tech text-[11px] text-[#555552]">
                      Nuestra IA usará su vibra, paleta y silueta para armar tus looks.
                    </p>
                  </div>
                </div>
              ) : (
                <div className="space-y-1">
                  <div className="font-display text-sm uppercase">Sube una foto de inspiración</div>
                  <p className="font-mono-tech text-[11px] text-[#555552]">
                    Look de referencia, pasarela o foto guardada · JPG, PNG o WEBP (máx. 8 MB).
                  </p>
                </div>
              )}

              <div className="flex flex-wrap items-center gap-2 shrink-0">
                <BrutalButton variant="surface" disabled={uploadingRef} onClick={() => refInput.current?.click()}>
                  <ImageUp className="w-4 h-4" />
                  {uploadingRef ? "Subiendo..." : referenceUrl ? "Cambiar foto" : "Subir foto"}
                </BrutalButton>
                {referenceUrl && (
                  <button
                    type="button"
                    onClick={() => setReferenceUrl(null)}
                    className="min-h-[44px] px-2 font-mono-tech text-xs font-bold uppercase text-[#C92A2A] cursor-pointer"
                  >
                    Quitar
                  </button>
                )}
              </div>
            </div>

            <div className="space-y-1.5">
              <label htmlFor="outfit-image-note" className="block font-mono-tech text-xs font-bold uppercase">
                Nota adicional sobre la imagen (opcional)
              </label>
              <input
                id="outfit-image-note"
                type="text"
                value={freePrompt}
                maxLength={MAX_FREE_PROMPT_LEN}
                onChange={(e) => setFreePrompt(e.target.value)}
                placeholder="Ej. Adaptar este estilo para oficina o clima lluvioso..."
                className="w-full p-2.5 bg-[#FFFFFF] brutal-border font-mono-tech text-xs focus:outline-none focus:ring-2 focus:ring-[#0047AB]"
              />
            </div>
          </div>
        )}

        <div className="bg-[#ECECE8] brutal-border p-3 flex flex-wrap items-center justify-between gap-3">
          <span className="font-mono-tech text-xs font-bold uppercase text-[#0A0A0A]">
            ¿No quieres escribir?
          </span>
          <BrutalButton variant="surface" onClick={() => setShowQuickControls((prev) => !prev)}>
            <SlidersHorizontal className="w-4 h-4" />
            {showQuickControls ? "Ocultar botones rápidos" : "Usar botones rápidos"}
          </BrutalButton>
        </div>

        {showQuickControls && (
          <OutfitQuickControls
            occasion={occasion}
            season={season}
            style={style}
            anchorIds={anchorIds}
            garments={garments}
            onOccasionChange={setOccasion}
            onSeasonChange={setSeason}
            onStyleChange={setStyle}
            onToggleAnchor={toggleAnchor}
          />
        )}

        <div className="flex flex-wrap items-center justify-between gap-3 pt-3 border-t-2 border-[#0A0A0A]">
          <span className="font-mono-tech text-xs text-[#555552]">
            {errorMsg ? (
              <span className="text-[#C92A2A] font-bold">{errorMsg}</span>
            ) : (
              "Nuestra IA combina únicamente prendas reales de tu clóset."
            )}
          </span>
          <BrutalButton variant="accent" disabled={loading || uploadingRef} onClick={() => void handleGenerate()}>
            <Sparkles className="w-4 h-4" />
            {loading ? "Generando..." : "Generar lookbook"}
          </BrutalButton>
        </div>
      </div>

      {outfits.length === 0 ? (
        <EmptyState
          title="Tu lookbook editorial está listo"
          description="Describe el outfit que buscas, sube una foto de inspiración o abre los botones rápidos."
        />
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
          {outfits.map((proposal, idx) => (
            <OutfitProposalCard
              key={proposal.id}
              index={idx}
              proposal={proposal}
              garments={garments}
              onJumpToScout={onJumpToScout}
            />
          ))}
        </div>
      )}
    </section>
  );
}
