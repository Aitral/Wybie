import { Pencil, Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import { BrutalButton, EmptyState } from "../../components/ui/BrutalPrimitives";
import { GarmentArtwork, resolveColorHex } from "../../components/ui/GarmentArtwork";
import { CATEGORY_LABELS, MAX_GARMENT_NAME_LEN } from "../../constants";
import type { Garment, GarmentCategory } from "../../types/api";

interface ClosetViewProps {
  garments: Garment[];
  onGoUpload: () => void;
  onRename: (id: string, nextName: string) => Promise<void>;
  onDelete: (id: string) => Promise<void>;
  onUseInOutfit: (id: string) => void;
}

const FILTER_OPTIONS: readonly { key: "all" | GarmentCategory; label: string }[] = [
  { key: "all", label: "Todo" },
  { key: "top", label: CATEGORY_LABELS.top },
  { key: "bottom", label: CATEGORY_LABELS.bottom },
  { key: "outerwear", label: CATEGORY_LABELS.outerwear },
  { key: "shoes", label: CATEGORY_LABELS.shoes },
  { key: "dress", label: CATEGORY_LABELS.dress },
  { key: "accessory", label: CATEGORY_LABELS.accessory },
];

export function ClosetView({
  garments,
  onGoUpload,
  onRename,
  onDelete,
  onUseInOutfit,
}: ClosetViewProps) {
  const [category, setCategory] = useState<"all" | GarmentCategory>("all");
  const [editingId, setEditingId] = useState<string | null>(null);
  const [draftName, setDraftName] = useState<string>("");
  const [editError, setEditError] = useState<string | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);

  const filtered =
    category === "all"
      ? garments
      : garments.filter((item) => item.category === category);

  function startEditing(item: Garment) {
    setEditingId(item.id);
    setDraftName(item.name);
    setEditError(null);
  }

  async function saveRename(id: string) {
    const trimmed = draftName.trim();
    if (!trimmed) {
      setEditError("El nombre no puede estar vacío.");
      return;
    }
    if (trimmed.length > MAX_GARMENT_NAME_LEN) {
      setEditError(`Máximo ${MAX_GARMENT_NAME_LEN} caracteres.`);
      return;
    }

    setBusyId(id);
    try {
      await onRename(id, trimmed);
      setEditingId(null);
      setEditError(null);
    } catch (err) {
      setEditError(err instanceof Error ? err.message : "No se pudo guardar.");
    } finally {
      setBusyId(null);
    }
  }

  return (
    <section data-enter className="space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-4 border-b-2 border-[#0A0A0A] pb-5">
        <div>
          <p className="font-mono-tech text-xs uppercase tracking-wider text-[#555552]">
            Inventario recortado y clasificado
          </p>
          <h1 className="font-display text-3xl md:text-4xl uppercase mt-1 leading-none">
            Mi Clóset
          </h1>
        </div>
        <BrutalButton variant="accent" onClick={onGoUpload}>
          <Plus className="w-4 h-4" />
          Subir prenda
        </BrutalButton>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap gap-2">
          {FILTER_OPTIONS.map((opt) => (
            <button
              key={opt.key}
              type="button"
              onClick={() => setCategory(opt.key)}
              className={`brutal-btn px-3 py-1.5 font-mono-tech text-xs font-bold uppercase ${
                category === opt.key
                  ? "bg-[#0A0A0A] text-[#FFFFFF]"
                  : "bg-[#F7F7F5] text-[#0A0A0A]"
              }`}
            >
              {opt.label}
            </button>
          ))}
        </div>
        <span className="font-mono-tech text-xs font-bold uppercase text-[#555552] tabular-nums">
          {filtered.length} prendas
        </span>
      </div>

      {filtered.length === 0 ? (
        <EmptyState
          title="No hay prendas en esta categoría"
          description="Sube una foto para que nuestra IA recorte el fondo y clasifique la prenda."
          action={
            <BrutalButton variant="accent" onClick={onGoUpload}>
              + Subir primera prenda
            </BrutalButton>
          }
        />
      ) : (
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-5">
          {filtered.map((item) => {
            const isEditing = editingId === item.id;
            const mainColor = item.colors[0];
            return (
              <article key={item.id} className="brutal-card brutal-card-interactive flex flex-col">
                <div className="drafting-grid border-b-2 border-[#0A0A0A] p-5 relative">
                  <span className="absolute top-2.5 left-2.5 font-mono-tech text-[11px] font-bold uppercase px-1.5 py-0.5 bg-[#FFFFFF] brutal-border">
                    {CATEGORY_LABELS[item.category]}
                  </span>
                  <GarmentArtwork
                    imageUrl={item.image_url}
                    name={item.name}
                    category={item.category}
                    colorHint={mainColor}
                  />
                </div>

                <div className="p-4 flex-1 flex flex-col justify-between gap-3">
                  <div>
                    {isEditing ? (
                      <div className="space-y-2">
                        <input
                          type="text"
                          value={draftName}
                          maxLength={MAX_GARMENT_NAME_LEN}
                          onChange={(e) => setDraftName(e.target.value)}
                          onKeyDown={(e) => {
                            if (e.key === "Enter") void saveRename(item.id);
                            if (e.key === "Escape") setEditingId(null);
                          }}
                          aria-label="Nuevo nombre de la prenda"
                          className="brutal-input font-mono-tech text-xs"
                        />
                        {editError && (
                          <p className="font-mono-tech text-xs text-[#C92A2A]">{editError}</p>
                        )}
                        <div className="grid grid-cols-2 gap-2">
                          <BrutalButton
                            variant="accent"
                            disabled={busyId === item.id}
                            onClick={() => void saveRename(item.id)}
                          >
                            Guardar
                          </BrutalButton>
                          <BrutalButton variant="surface" onClick={() => setEditingId(null)}>
                            Cancelar
                          </BrutalButton>
                        </div>
                      </div>
                    ) : (
                      <div className="flex items-start justify-between gap-2">
                        <h2 className="font-display text-sm uppercase leading-tight">
                          {item.name}
                        </h2>
                        <button
                          type="button"
                          onClick={() => startEditing(item)}
                          aria-label={`Renombrar ${item.name}`}
                          className="min-w-[44px] min-h-[44px] -mt-2 -mr-2 flex items-center justify-center text-[#555552] hover:text-[#0047AB] cursor-pointer"
                        >
                          <Pencil className="w-4 h-4" />
                        </button>
                      </div>
                    )}

                    <div className="mt-2 flex flex-wrap items-center gap-1.5">
                      {mainColor && (
                        <span className="inline-flex items-center gap-1 font-mono-tech text-xs bg-[#ECECE8] px-1.5 py-0.5 border border-[#0A0A0A]">
                          <span
                            className="w-2.5 h-2.5 border border-[#0A0A0A] inline-block"
                            style={{ backgroundColor: resolveColorHex(mainColor) }}
                          />
                          {mainColor}
                        </span>
                      )}
                      {item.style_tags.slice(0, 2).map((tag) => (
                        <span key={tag} className="font-mono-tech text-xs text-[#555552]">
                          #{tag}
                        </span>
                      ))}
                    </div>
                  </div>

                  <div className="flex items-center justify-between pt-2 border-t border-black/15">
                    <button
                      type="button"
                      onClick={() => onUseInOutfit(item.id)}
                      className="min-h-[44px] font-mono-tech text-xs font-bold uppercase underline underline-offset-4 text-[#0047AB] cursor-pointer"
                    >
                      Usar en outfit
                    </button>
                    <button
                      type="button"
                      onClick={() => void onDelete(item.id)}
                      aria-label={`Eliminar ${item.name}`}
                      className="min-h-[44px] px-2 inline-flex items-center gap-1 font-mono-tech text-xs font-bold uppercase text-[#C92A2A] cursor-pointer"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                      Eliminar
                    </button>
                  </div>
                </div>
              </article>
            );
          })}
        </div>
      )}
    </section>
  );
}
