import { ArrowRight } from "lucide-react";
import type { ReactNode } from "react";
import { BrutalButton } from "../../components/ui/BrutalPrimitives";
import {
  BgRemoverFeatureVisual,
  CategorizerFeatureVisual,
  OutfitsFeatureVisual,
  ScoutFeatureVisual,
  UploadFeatureVisual,
} from "./FeatureVisuals";

export type WorkspaceView = "closet" | "upload" | "scout" | "outfits";

interface FeatureSectionSpec {
  id: string;
  eyebrow: string;
  title: string;
  description: string;
  highlights: readonly string[];
  ctaLabel: string;
  target: WorkspaceView;
  visual: ReactNode;
}

const FEATURE_SECTIONS: readonly FeatureSectionSpec[] = [
  {
    id: "funcion-subir",
    eyebrow: "Función 01 · Ingesta móvil y PC",
    title: "Sube tus prendas en segundos.",
    description:
      "Toma una foto directo con la cámara del celular o arrastra archivos desde tu computadora sin escribir prompts ni conversar con un chat.",
    highlights: ["Soporta JPG, PNG y WEBP hasta 8 MB", "Validación automática del archivo"],
    ctaLabel: "Subir prenda",
    target: "upload",
    visual: <UploadFeatureVisual />,
  },
  {
    id: "funcion-fondos",
    eyebrow: "Función 02 · Limpieza con IA",
    title: "Limpiador automático de fondos.",
    description:
      "Nuestra IA procesa cada fotografía en segundo plano para recortar la prenda en PNG transparente, lista para combinar como catálogo real.",
    highlights: ["Progreso por pasos en tiempo real", "Conserva respaldo de la foto original"],
    ctaLabel: "Probar recorte",
    target: "upload",
    visual: <BgRemoverFeatureVisual />,
  },
  {
    id: "funcion-categorias",
    eyebrow: "Función 03 · Clasificación con IA",
    title: "Categorización automática y edición rápida.",
    description:
      "Nuestra IA detecta categoría, colores, estilo y temporadas automáticamente. Si quieres personalizar el nombre de una pieza, lo editas con un clic.",
    highlights: ["Filtros por categoría en tu clóset", "Renombrado instantáneo sin recargar"],
    ctaLabel: "Explorar clóset",
    target: "closet",
    visual: <CategorizerFeatureVisual />,
  },
  {
    id: "funcion-buscador",
    eyebrow: "Función 04 · Búsqueda en línea",
    title: "Busca prendas por foto, texto o link.",
    description:
      "Pega un enlace de tienda, describe una prenda o sube una imagen de referencia para que nuestra IA encuentre opciones en línea y las guarde en tu clóset.",
    highlights: ["Extracción de precio, tienda e imagen", "Importación directa con + Al clóset"],
    ctaLabel: "Abrir Buscador",
    target: "scout",
    visual: <ScoutFeatureVisual />,
  },
  {
    id: "funcion-outfits",
    eyebrow: "Función 05 · Creador de outfits",
    title: "Creador de outfits con tu inventario real.",
    description:
      "Describe libremente qué outfit quieres, sube una imagen de inspiración o usa los botones rápidos de ocasión, temporada y estilo para recibir un Lookbook armado con tu ropa real.",
    highlights: ["Detecta piezas faltantes del look", "Salto directo al Buscador"],
    ctaLabel: "Crear outfits",
    target: "outfits",
    visual: <OutfitsFeatureVisual />,
  },
];

export function FeatureSections({
  onNavigate,
}: {
  onNavigate: (view: WorkspaceView) => void;
}) {
  return (
    <div className="space-y-12">
      {FEATURE_SECTIONS.map((section, idx) => {
        const reverseOnDesktop = idx % 2 === 1;
        return (
          <section
            key={section.id}
            id={section.id}
            aria-labelledby={`heading-${section.id}`}
            className="grid grid-cols-1 lg:grid-cols-12 gap-8 items-center border-b-2 border-[#0A0A0A] pb-12"
          >
            <div
              className={`lg:col-span-6 space-y-5 ${
                reverseOnDesktop ? "lg:order-2" : "lg:order-1"
              }`}
            >
              <p className="font-mono-tech text-xs font-bold uppercase tracking-wider text-[#0047AB]">
                {section.eyebrow}
              </p>
              <h2
                id={`heading-${section.id}`}
                className="font-display text-2xl sm:text-3xl lg:text-4xl uppercase leading-[1.02]"
              >
                {section.title}
              </h2>
              <p className="font-mono-tech text-xs sm:text-sm leading-relaxed text-[#555552]">
                {section.description}
              </p>

              <ul className="space-y-2 font-mono-tech text-xs">
                {section.highlights.map((item) => (
                  <li key={item} className="p-2.5 bg-[#ECECE8] brutal-border font-bold">
                    {item}
                  </li>
                ))}
              </ul>

              <div className="pt-1">
                <BrutalButton variant="accent" onClick={() => onNavigate(section.target)}>
                  {section.ctaLabel}
                  <ArrowRight className="w-4 h-4" />
                </BrutalButton>
              </div>
            </div>

            <div
              className={`lg:col-span-6 ${
                reverseOnDesktop ? "lg:order-1" : "lg:order-2"
              }`}
            >
              {section.visual}
            </div>
          </section>
        );
      })}
    </div>
  );
}
