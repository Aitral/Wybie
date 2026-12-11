import { OCCASIONS, SEASON_LABELS, STYLES } from "../../constants";
import type { Garment, Season } from "../../types/api";
import { SEASONS_LIST } from "./outfitRequest";

interface OutfitQuickControlsProps {
  occasion: string;
  season: Season;
  style: string;
  anchorIds: string[];
  garments: Garment[];
  onOccasionChange: (value: string) => void;
  onSeasonChange: (value: Season) => void;
  onStyleChange: (value: string) => void;
  onToggleAnchor: (id: string) => void;
}

const MAX_DISPLAY_ANCHORS = 8;

export function OutfitQuickControls({
  occasion,
  season,
  style,
  anchorIds,
  garments,
  onOccasionChange,
  onSeasonChange,
  onStyleChange,
  onToggleAnchor,
}: OutfitQuickControlsProps) {
  return (
    <div className="bg-[#F7F7F5] brutal-border p-4 space-y-4">
      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        <div className="space-y-2">
          <span className="block font-mono-tech text-xs font-bold uppercase">Ocasión</span>
          <div className="flex flex-wrap gap-2">
            {OCCASIONS.map((item) => (
              <button
                key={item}
                type="button"
                onClick={() => onOccasionChange(item)}
                className={`brutal-btn px-3 py-1.5 font-mono-tech text-xs font-bold uppercase ${
                  occasion === item
                    ? "bg-[#0A0A0A] text-[#FFFFFF]"
                    : "bg-[#FFFFFF] text-[#0A0A0A]"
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
                onClick={() => onSeasonChange(item)}
                className={`brutal-btn px-3 py-1.5 font-mono-tech text-xs font-bold uppercase ${
                  season === item
                    ? "bg-[#0A0A0A] text-[#FFFFFF]"
                    : "bg-[#FFFFFF] text-[#0A0A0A]"
                }`}
              >
                {SEASON_LABELS[item]}
              </button>
            ))}
          </div>
        </div>
      </div>

      <div className="space-y-2">
        <span className="block font-mono-tech text-xs font-bold uppercase">Estilo</span>
        <div className="flex flex-wrap gap-2">
          {STYLES.map((item) => (
            <button
              key={item}
              type="button"
              onClick={() => onStyleChange(item)}
              className={`brutal-btn px-3 py-1.5 font-mono-tech text-xs font-bold uppercase ${
                style === item
                  ? "bg-[#0047AB] text-[#FFFFFF]"
                  : "bg-[#FFFFFF] text-[#0A0A0A]"
              }`}
            >
              {item}
            </button>
          ))}
        </div>
      </div>

      {garments.length > 0 && (
        <div className="space-y-2">
          <span className="block font-mono-tech text-xs font-bold uppercase">
            Fijar hasta 2 prendas ancla del clóset (opcional)
          </span>
          <div className="flex flex-wrap gap-2">
            {garments.slice(0, MAX_DISPLAY_ANCHORS).map((item) => {
              const selected = anchorIds.includes(item.id);
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onToggleAnchor(item.id)}
                  className={`brutal-btn px-3 py-1.5 font-mono-tech text-xs font-bold ${
                    selected
                      ? "bg-[#0047AB] text-[#FFFFFF]"
                      : "bg-[#FFFFFF] text-[#0A0A0A]"
                  }`}
                >
                  {item.name}
                </button>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}
