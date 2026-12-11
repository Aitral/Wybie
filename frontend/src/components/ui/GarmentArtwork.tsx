import { useState } from "react";
import { resolveAssetUrl } from "../../services/client";
import type { GarmentCategory } from "../../types/api";

interface GarmentArtworkProps {
  imageUrl: string;
  name: string;
  category: GarmentCategory;
  colorHint?: string;
  compact?: boolean;
}

const COLOR_SWATCH_MAP: Record<string, string> = {
  negro: "#141414",
  carbón: "#262626",
  blanco: "#FFFFFF",
  hueso: "#EFECE4",
  beige: "#D6C5A9",
  "azul índigo": "#284B7A",
  "azul klein": "#0047AB",
  celeste: "#93B7D9",
  oliva: "#4D5D42",
  café: "#5C4033",
};

export function resolveColorHex(colorName?: string): string {
  if (!colorName) return "#262626";
  return COLOR_SWATCH_MAP[colorName.trim().toLowerCase()] ?? "#284B7A";
}

function isRenderablePhoto(url: string): boolean {
  return (
    url.startsWith("/") ||
    url.startsWith("http://") ||
    url.startsWith("https://") ||
    url.startsWith("blob:")
  );
}

function CategorySvg({
  category,
  fillHex,
  sizeClass,
}: {
  category: GarmentCategory;
  fillHex: string;
  sizeClass: string;
}) {
  const stroke = "#0A0A0A";
  return (
    <svg viewBox="0 0 120 120" className={`garment-media mx-auto ${sizeClass}`} aria-hidden="true">
      {category === "outerwear" && (
        <>
          <path
            d="M35 22 L50 18 L60 32 L70 18 L85 22 L106 46 L94 58 L84 48 L84 102 L36 102 L36 48 L26 58 L14 46 Z"
            fill={fillHex}
            stroke={stroke}
            strokeWidth="3"
          />
          <line x1="60" y1="32" x2="60" y2="102" stroke={stroke} strokeWidth="2.5" />
          <rect x="42" y="54" width="12" height="14" fill="none" stroke={stroke} strokeWidth="2" />
          <rect x="66" y="54" width="12" height="14" fill="none" stroke={stroke} strokeWidth="2" />
        </>
      )}
      {category === "top" && (
        <path
          d="M38 22 Q60 34 82 22 L104 38 L92 54 L82 48 L82 100 L38 100 L38 48 L28 54 L16 38 Z"
          fill={fillHex}
          stroke={stroke}
          strokeWidth="3"
        />
      )}
      {category === "bottom" && (
        <>
          <path
            d="M36 18 L84 18 L90 104 L66 104 L60 54 L54 104 L30 104 Z"
            fill={fillHex}
            stroke={stroke}
            strokeWidth="3"
          />
          <line x1="36" y1="28" x2="84" y2="28" stroke={stroke} strokeWidth="2" />
        </>
      )}
      {category === "shoes" && (
        <>
          <path
            d="M24 44 L52 44 L58 68 L96 74 L98 90 L22 90 Z"
            fill={fillHex}
            stroke={stroke}
            strokeWidth="3"
          />
          <rect x="20" y="90" width="80" height="10" fill={stroke} />
        </>
      )}
      {category === "dress" && (
        <path
          d="M42 18 L60 28 L78 18 L86 44 L96 104 L24 104 L34 44 Z"
          fill={fillHex}
          stroke={stroke}
          strokeWidth="3"
        />
      )}
      {category === "accessory" && (
        <>
          <rect x="30" y="42" width="60" height="54" fill={fillHex} stroke={stroke} strokeWidth="3" />
          <path d="M44 42 C44 22 76 22 76 42" fill="none" stroke={stroke} strokeWidth="3" />
        </>
      )}
    </svg>
  );
}

export function GarmentArtwork({
  imageUrl,
  name,
  category,
  colorHint,
  compact = false,
}: GarmentArtworkProps) {
  const [imgFailed, setImgFailed] = useState<boolean>(false);
  const sizeClass = compact ? "w-16 h-16" : "w-28 h-28";

  if (isRenderablePhoto(imageUrl) && !imgFailed) {
    return (
      <img
        src={resolveAssetUrl(imageUrl)}
        alt={name}
        onError={() => setImgFailed(true)}
        className={`garment-media mx-auto object-contain ${sizeClass}`}
      />
    );
  }

  return (
    <CategorySvg
      category={category}
      fillHex={resolveColorHex(colorHint)}
      sizeClass={sizeClass}
    />
  );
}
