import { ArrowRight, Plus, Sparkles } from "lucide-react";
import { BrutalButton } from "../../components/ui/BrutalPrimitives";
import { GarmentArtwork } from "../../components/ui/GarmentArtwork";
import { FeatureSections, type WorkspaceView } from "./FeatureSections";

interface LandingViewProps {
  garmentCount: number;
  onNavigate: (view: WorkspaceView) => void;
}

export function LandingView({ garmentCount, onNavigate }: LandingViewProps) {
  return (
    <div data-enter className="space-y-12">
      {/* Hero Editorial en 2 columnas */}
      <section
        aria-label="Presentación de Wybie"
        className="grid grid-cols-1 lg:grid-cols-12 gap-8 items-center border-b-2 border-[#0A0A0A] pb-10"
      >
        <div className="lg:col-span-7 space-y-6">
          <p className="font-mono-tech text-xs font-bold uppercase tracking-wider text-[#0047AB]">
            Clóset virtual con IA · Web y móvil · Sin chat
          </p>

          <h1 className="font-display text-4xl sm:text-5xl lg:text-6xl uppercase leading-[0.95]">
            Tu clóset real, ordenado por nuestra IA.
          </h1>

          <p className="font-mono-tech text-sm leading-relaxed text-[#555552] max-w-xl">
            Sube fotos de tu ropa, pega enlaces de tiendas o elige ocasión y clima. Nuestra IA
            recorta fondos, categoriza prendas, busca piezas en línea y arma outfits listos con lo
            que ya tienes.
          </p>

          <div className="flex flex-wrap gap-3">
            <BrutalButton variant="accent" onClick={() => onNavigate("closet")}>
              Abrir mi clóset
              <ArrowRight className="w-4 h-4" />
            </BrutalButton>
            <BrutalButton variant="surface" onClick={() => onNavigate("upload")}>
              <Plus className="w-4 h-4" />
              Subir primera prenda
            </BrutalButton>
          </div>

          <div className="grid grid-cols-3 gap-3 pt-2 max-w-lg">
            <div className="bg-[#F7F7F5] brutal-border p-3">
              <div className="font-display text-xl tabular-nums">05</div>
              <div className="font-mono-tech text-[11px] uppercase text-[#555552]">
                Funciones con IA
              </div>
            </div>
            <div className="bg-[#F7F7F5] brutal-border p-3">
              <div className="font-display text-xl tabular-nums">00</div>
              <div className="font-mono-tech text-[11px] uppercase text-[#555552]">
                Cajas de chat
              </div>
            </div>
            <div className="bg-[#F7F7F5] brutal-border p-3">
              <div className="font-display text-xl tabular-nums">
                {String(garmentCount).padStart(2, "0")}
              </div>
              <div className="font-mono-tech text-[11px] uppercase text-[#555552]">
                Prendas listas
              </div>
            </div>
          </div>
        </div>

        {/* Muestra en vivo del flujo del producto */}
        <div className="lg:col-span-5">
          <article className="brutal-card flex flex-col">
            <div className="bg-[#0A0A0A] text-[#FFFFFF] px-4 py-3 flex items-center justify-between">
              <span className="font-mono-tech text-xs font-bold uppercase">
                Nuestra IA · Wybie
              </span>
              <span className="font-mono-tech text-[11px] font-bold uppercase px-2 py-0.5 bg-[#0047AB] text-[#FFFFFF]">
                100% LISTO
              </span>
            </div>

            <div className="drafting-grid border-b-2 border-[#0A0A0A] p-6 relative">
              <span className="absolute top-3 left-3 font-mono-tech text-[11px] font-bold uppercase px-2 py-0.5 bg-[#FFFFFF] brutal-border">
                Abrigos
              </span>
              <span className="absolute top-3 right-3 font-mono-tech text-[11px] font-bold uppercase px-2 py-0.5 bg-[#0047AB] text-[#FFFFFF] brutal-border">
                Sin fondo
              </span>
              <GarmentArtwork
                imageUrl="demo://outerwear"
                name="Chamarra denim oversized"
                category="outerwear"
                colorHint="azul klein"
              />
            </div>

            <div className="p-4 space-y-4">
              <div>
                <h2 className="font-display text-base uppercase">
                  Chamarra denim oversized
                </h2>
                <div className="mt-2 flex flex-wrap gap-1.5 font-mono-tech text-[11px]">
                  <span className="px-2 py-0.5 bg-[#ECECE8] border border-[#0A0A0A] uppercase">
                    Azul Klein
                  </span>
                  <span className="px-2 py-0.5 bg-[#ECECE8] border border-[#0A0A0A] uppercase">
                    Otoño
                  </span>
                  <span className="px-2 py-0.5 bg-[#ECECE8] border border-[#0A0A0A] uppercase">
                    Editorial
                  </span>
                </div>
              </div>

              <div className="space-y-1.5">
                <div className="flex justify-between font-mono-tech text-[11px] font-bold uppercase">
                  <span>Fondo recortado y clasificado</span>
                  <span className="tabular-nums">100%</span>
                </div>
                <div className="w-full h-3 bg-[#ECECE8] brutal-border overflow-hidden">
                  <div className="h-full bg-[#0047AB]" style={{ width: "100%" }} />
                </div>
              </div>

              <div className="p-3 bg-[#ECECE8] brutal-border flex items-center justify-between gap-2">
                <span className="font-mono-tech text-[11px] font-bold uppercase">
                  Look 01 listo · 3 prendas reales
                </span>
                <button
                  type="button"
                  onClick={() => onNavigate("outfits")}
                  className="font-mono-tech text-[11px] font-bold uppercase underline underline-offset-4 text-[#0047AB] cursor-pointer"
                >
                  Ver lookbook
                </button>
              </div>
            </div>
          </article>
        </div>
      </section>

      <FeatureSections onNavigate={onNavigate} />

      {/* Banda final de acción */}
      <section className="bg-[#0A0A0A] text-[#FFFFFF] brutal-border brutal-shadow p-6 md:p-10 flex flex-col md:flex-row md:items-center justify-between gap-6">
        <div className="space-y-2 max-w-xl">
          <p className="font-mono-tech text-xs uppercase text-[#ECECE8]">
            Listo para usar en celular y computadora
          </p>
          <h2 className="font-display text-2xl md:text-3xl uppercase leading-tight">
            Organiza tu ropa y arma outfits en minutos.
          </h2>
        </div>

        <div className="flex flex-wrap gap-3">
          <BrutalButton variant="accent" onClick={() => onNavigate("closet")}>
            Entrar al clóset
            <ArrowRight className="w-4 h-4" />
          </BrutalButton>
          <BrutalButton variant="surface" onClick={() => onNavigate("outfits")}>
            <Sparkles className="w-4 h-4" />
            Generar lookbook
          </BrutalButton>
        </div>
      </section>
    </div>
  );
}
