import { ImageUp, Sparkles } from "lucide-react";
import { type ChangeEvent, useRef, useState } from "react";
import { BrutalButton, EmptyState } from "../../components/ui/BrutalPrimitives";
import { GarmentArtwork } from "../../components/ui/GarmentArtwork";
import {
  ALLOWED_IMAGE_TYPES,
  MAX_UPLOAD_BYTES,
  OCCASIONS,
  SEASON_LABELS,
  STYLES,
} from "../../constants";
import type { Garment, OutfitProposal, OutfitRequest, Season } from "../../types/api";

interface OutfitsViewProps {
  garments: Garment[];
  outfits: OutfitProposal[];
  initialAnchorId: string | null;
  onGenerateOutfits: (request: OutfitRequest) => Promise<OutfitProposal[]>;
  onUploadReference: (file: File) => Promise<string>;
  onJumpToScout: (query: string) => void;
}

const SEASONS_LIST: readonly Season[] = ["primavera", "verano", "otono", "invierno"];

export function OutfitsView({
  garments,
  outfits,
  initialAnchorId,
  onGenerateOutfits,
  onUploadReference,
  onJumpToScout,
}: OutfitsViewProps) {
  const refInput = useRef<HTMLInputElement | null>(null);
  const [occasion, setOccasion] = useState<string>(OCCASIONS[0]);
  const [season, setSeason] = useState<Season>("otono");
  const [style, setStyle] = useState<string>(STYLES[0]);
  const [anchorIds, setAnchorIds] = useState<string[]>(
    initialAnchorId ? [initialAnchorId] : [],
  );
  const [referenceUrl, setReferenceUrl] = useState<string | null>(null);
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
      setErrorMsg("Usa una foto de referencia JPG, PNG o WEBP de máximo 8 MB.");
      return;
    }

    setErrorMsg(null);
    try {
      const url = await onUploadReference(file);
      setReferenceUrl(url);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : "No se pudo subir la referencia.");
    }
  }

  async function handleGenerate() {
    if (garments.length < 2) {
      setErrorMsg("Necesitas al menos 2 prendas en tu clóset para generar un lookbook.");
      return;
    }

    setLoading(true);
    setErrorMsg(null);
    try {
      await onGenerateOutfits({
        anchor_garment_ids: anchorIds,
        occasion,
        season,
        style,
        reference_image_url: referenceUrl,
      });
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
        <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
          <div className="space-y-2">
            <span className="block font-mono-tech text-xs font-bold uppercase">Ocasión</span>
            <div className="flex flex-wrap gap-2">
              {OCCASIONS.map((item) => (
                <button
                  key={item}
                  type="button"
                  onClick={() => setOccasion(item)}
                  className={`brutal-btn px-3 py-1.5 font-mono-tech text-xs font-bold uppercase ${
                    occasion === item
                      ? "bg-[#0A0A0A] text-[#FFFFFF]"
                      : "bg-[#F7F7F5] text-[#0A0A0A]"
                  }`}
                >
                  {item}
                </button>
              ))}
            </div>
          </div>

          <div className="space-y-2">
            <span className="block font-mono-tech text-xs font-bold uppercase">Temporada</span>
            <div className="flex flex-wrap gap-2">
              {SEASONS_LIST.map((item) => (
                <button
                  key={item}
                  type="button"
                  onClick={() => setSeason(item)}
                  className={`brutal-btn px-3 py-1.5 font-mono-tech text-xs font-bold uppercase ${
                    season === item
                      ? "bg-[#0A0A0A] text-[#FFFFFF]"
                      : "bg-[#F7F7F5] text-[#0A0A0A]"
                  }`}
                >
                  {SEASON_LABELS[item]}
                </button>
              ))}
            </div>
          </div>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
          <div className="space-y-2">
            <span className="block font-mono-tech text-xs font-bold uppercase">Estilo</span>
            <div className="flex flex-wrap gap-2">
              {STYLES.map((item) => (
                <button
                  key={item}
                  type="button"
                  onClick={() => setStyle(item)}
                  className={`brutal-btn px-3 py-1.5 font-mono-tech text-xs font-bold uppercase ${
                    style === item
                      ? "bg-[#0047AB] text-[#FFFFFF]"
                      : "bg-[#F7F7F5] text-[#0A0A0A]"
                  }`}
                >
                  {item}
                </button>
              ))}
            </div>
          </div>

          <div className="space-y-2">
            <span className="block font-mono-tech text-xs font-bold uppercase">
              Imagen de referencia (opcional)
            </span>
            <input
              ref={refInput}
              type="file"
              accept="image/jpeg,image/png,image/webp"
              onChange={(e) => void handleReferencePick(e)}
              className="hidden"
            />
            <div className="flex flex-wrap items-center gap-2">
              <BrutalButton variant="surface" onClick={() => refInput.current?.click()}>
                <ImageUp className="w-4 h-4" />
                {referenceUrl ? "Referencia cargada" : "Subir referencia"}
              </BrutalButton>
              {referenceUrl && (
                <button
                  type="button"
                  onClick={() => setReferenceUrl(null)}
                  className="min-h-[44px] font-mono-tech text-xs font-bold uppercase text-[#C92A2A] cursor-pointer"
                >
                  Quitar
                </button>
              )}
            </div>
          </div>
        </div>

        <div className="space-y-2">
          <span className="block font-mono-tech text-xs font-bold uppercase">
            Fijar hasta 2 prendas ancla del clóset (opcional)
          </span>
          <div className="flex flex-wrap gap-2">
            {garments.slice(0, 8).map((item) => {
              const selected = anchorIds.includes(item.id);
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => toggleAnchor(item.id)}
                  className={`brutal-btn px-3 py-1.5 font-mono-tech text-xs font-bold ${
                    selected
                      ? "bg-[#0047AB] text-[#FFFFFF]"
                      : "bg-[#F7F7F5] text-[#0A0A0A]"
                  }`}
                >
                  {item.name}
                </button>
              );
            })}
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 pt-3 border-t-2 border-[#0A0A0A]">
          <span className="font-mono-tech text-xs text-[#555552]">
            {errorMsg ? (
              <span className="text-[#C92A2A] font-bold">{errorMsg}</span>
            ) : (
              "Nuestra IA combina únicamente prendas reales de tu clóset."
            )}
          </span>
          <BrutalButton variant="accent" disabled={loading} onClick={() => void handleGenerate()}>
            <Sparkles className="w-4 h-4" />
            {loading ? "Generando..." : "Generar lookbook"}
          </BrutalButton>
        </div>
      </div>

      {outfits.length === 0 ? (
        <EmptyState
          title="Tu lookbook editorial está listo"
          description="Elige ocasión, temporada y prendas ancla para que nuestra IA arme combinaciones reales."
        />
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
          {outfits.map((proposal, idx) => {
            const pieces = proposal.garment_ids
              .map((id) => garments.find((g) => g.id === id))
              .filter((g): g is Garment => Boolean(g));
            return (
              <article key={proposal.id} className="brutal-card flex flex-col">
                <div className="bg-[#0A0A0A] text-[#FFFFFF] px-4 py-3 flex items-center justify-between gap-2">
                  <span className="font-display text-base uppercase">
                    LOOK 0{idx + 1} · {proposal.title}
                  </span>
                  <div className="flex gap-1.5">
                    {proposal.palette.map((hex, cIdx) => (
                      <span
                        key={`${hex}-${cIdx}`}
                        className="w-4 h-4 border border-[#FFFFFF] inline-block"
                        style={{ backgroundColor: hex }}
                      />
                    ))}
                  </div>
                </div>

                <div className="drafting-grid border-b-2 border-[#0A0A0A] p-4 grid grid-cols-3 gap-2">
                  {pieces.map((piece) => (
                    <div key={piece.id} className="bg-[#FFFFFF] brutal-border p-2 text-center">
                      <GarmentArtwork
                        imageUrl={piece.image_url}
                        name={piece.name}
                        category={piece.category}
                        colorHint={piece.colors[0]}
                        compact
                      />
                      <div className="font-mono-tech text-[11px] font-bold uppercase mt-1 truncate">
                        {piece.name}
                      </div>
                    </div>
                  ))}
                </div>

                <div className="p-4 space-y-4 flex-1 flex flex-col justify-between">
                  <p className="font-mono-tech text-xs leading-relaxed">
                    {proposal.editorial_note}
                  </p>
                  {proposal.missing_piece_query ? (
                    <div className="p-3 bg-[#ECECE8] brutal-border flex flex-wrap items-center justify-between gap-2">
                      <div>
                        <span className="font-mono-tech text-xs font-bold uppercase text-[#C92A2A] block">
                          Pieza sugerida faltante
                        </span>
                        <span className="font-mono-tech text-xs font-bold">
                          {proposal.missing_piece_query}
                        </span>
                      </div>
                      <BrutalButton
                        variant="accent"
                        onClick={() => onJumpToScout(proposal.missing_piece_query ?? "")}
                      >
                        Buscar esta pieza
                      </BrutalButton>
                    </div>
                  ) : (
                    <div className="font-mono-tech text-xs font-bold uppercase text-[#555552]">
                      100% armado con prendas de tu clóset
                    </div>
                  )}
                </div>
              </article>
            );
          })}
        </div>
      )}
    </section>
  );
}
