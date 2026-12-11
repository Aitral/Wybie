import { Camera, Pencil, Search } from "lucide-react";

export function UploadFeatureVisual() {
  return (
    <div className="brutal-card p-5 space-y-4">
      <div className="bg-[#0A0A0A] text-[#FFFFFF] px-3 py-2 flex items-center justify-between font-mono-tech text-[11px] font-bold uppercase">
        <span>Cámara móvil / Archivo</span>
        <span>Máx. 8 MB</span>
      </div>

      <div className="drafting-grid brutal-border border-dashed p-6 text-center space-y-3">
        <div className="w-12 h-12 mx-auto bg-[#0047AB] text-[#FFFFFF] flex items-center justify-center">
          <Camera className="w-5 h-5" />
        </div>
        <div className="font-display text-base uppercase">Sube tu fotografía</div>
        <div className="flex flex-wrap justify-center gap-1.5 font-mono-tech text-[11px] uppercase">
          <span className="px-2 py-0.5 bg-[#FFFFFF] brutal-border">JPG</span>
          <span className="px-2 py-0.5 bg-[#FFFFFF] brutal-border">PNG</span>
          <span className="px-2 py-0.5 bg-[#FFFFFF] brutal-border">WEBP</span>
        </div>
      </div>

      <div className="p-2.5 bg-[#ECECE8] brutal-border flex items-center justify-between font-mono-tech text-[11px] font-bold uppercase">
        <span>Verificación automática</span>
        <span className="text-[#0047AB]">Archivo válido</span>
      </div>
    </div>
  );
}

export function BgRemoverFeatureVisual() {
  return (
    <div className="brutal-card p-5 space-y-4">
      <div className="bg-[#0A0A0A] text-[#FFFFFF] px-3 py-2 flex items-center justify-between font-mono-tech text-[11px] font-bold uppercase">
        <span>Nuestra IA · Recorte automático</span>
        <span className="px-1.5 py-0.5 bg-[#0047AB]">PNG</span>
      </div>

      <div className="grid grid-cols-2 gap-3">
        <div className="bg-[#ECECE8] brutal-border p-3 text-center space-y-2">
          <span className="inline-block font-mono-tech text-[10px] font-bold uppercase px-1.5 py-0.5 bg-[#FFFFFF] border border-[#0A0A0A]">
            Original
          </span>
          <img
            src="/images/landing/denim-jacket-raw.jpg"
            alt="Chamarra denim en fotografía original con fondo doméstico"
            className="w-full h-36 object-cover brutal-border bg-[#FFFFFF]"
          />
        </div>

        <div className="drafting-grid brutal-border p-3 text-center space-y-2">
          <span className="inline-block font-mono-tech text-[10px] font-bold uppercase px-1.5 py-0.5 bg-[#0047AB] text-[#FFFFFF]">
            Sin fondo
          </span>
          <img
            src="/images/landing/denim-jacket-clean.jpg"
            alt="Chamarra denim con fondo recortado"
            className="w-full h-36 object-contain mix-blend-multiply mx-auto"
          />
        </div>
      </div>

      <div className="space-y-1">
        <div className="flex justify-between font-mono-tech text-[11px] font-bold uppercase">
          <span>Fondo eliminado</span>
          <span>100%</span>
        </div>
        <div className="w-full h-3 bg-[#ECECE8] brutal-border">
          <div className="h-full bg-[#0047AB]" style={{ width: "100%" }} />
        </div>
      </div>
    </div>
  );
}

export function CategorizerFeatureVisual() {
  return (
    <div className="brutal-card flex flex-col">
      <div className="drafting-grid border-b-2 border-[#0A0A0A] p-5 relative">
        <span className="absolute top-3 left-3 font-mono-tech text-[11px] font-bold uppercase px-2 py-0.5 bg-[#FFFFFF] brutal-border">
          Inferiores
        </span>
        <img
          src="/images/landing/trousers-charcoal.jpg"
          alt="Pantalón sastre pinzas gris carbón"
          className="w-full h-48 object-contain mix-blend-multiply mx-auto"
        />
      </div>

      <div className="p-4 space-y-3">
        <div className="flex items-center justify-between gap-2">
          <span className="font-display text-sm uppercase">Pantalón sastre pinzas</span>
          <span className="inline-flex items-center gap-1 font-mono-tech text-[11px] font-bold uppercase text-[#0047AB]">
            <Pencil className="w-3.5 h-3.5" />
            Renombrar
          </span>
        </div>
        <div className="flex flex-wrap gap-1.5 font-mono-tech text-[11px] uppercase">
          <span className="px-2 py-0.5 bg-[#ECECE8] border border-[#0A0A0A]">Carbón</span>
          <span className="px-2 py-0.5 bg-[#ECECE8] border border-[#0A0A0A]">#Editorial</span>
          <span className="px-2 py-0.5 bg-[#ECECE8] border border-[#0A0A0A]">Otoño</span>
        </div>
      </div>
    </div>
  );
}

export function ScoutFeatureVisual() {
  return (
    <div className="brutal-card p-5 space-y-4">
      <div className="grid grid-cols-3 gap-2 font-mono-tech text-[11px] font-bold uppercase">
        <div className="p-2 text-center bg-[#0047AB] text-[#FFFFFF] brutal-border">Texto</div>
        <div className="p-2 text-center bg-[#FFFFFF] brutal-border">Link</div>
        <div className="p-2 text-center bg-[#FFFFFF] brutal-border">Imagen</div>
      </div>

      <div className="p-2.5 bg-[#ECECE8] brutal-border flex items-center gap-2 font-mono-tech text-xs">
        <Search className="w-4 h-4 text-[#0047AB] shrink-0" />
        <span className="truncate">mocasines suela track negros</span>
      </div>

      <div className="bg-[#FFFFFF] brutal-border p-3 flex items-center justify-between gap-3">
        <div className="flex items-center gap-3 min-w-0">
          <div className="w-16 h-16 bg-[#FFFFFF] brutal-border p-1 shrink-0">
            <img
              src="/images/landing/loafers-black.jpg"
              alt="Mocasín suela track piel negro"
              className="w-full h-full object-contain"
            />
          </div>
          <div className="min-w-0">
            <div className="font-mono-tech text-[11px] uppercase text-[#555552]">Zara</div>
            <div className="font-display text-sm uppercase truncate">Mocasín suela track</div>
            <div className="font-mono-tech text-xs font-bold">$1,299 MXN</div>
          </div>
        </div>
        <span className="px-2.5 py-1.5 bg-[#0047AB] text-[#FFFFFF] font-mono-tech text-[11px] font-bold uppercase shrink-0">
          + Al clóset
        </span>
      </div>
    </div>
  );
}

export function OutfitsFeatureVisual() {
  return (
    <div className="brutal-card flex flex-col">
      <div className="bg-[#0A0A0A] text-[#FFFFFF] px-4 py-3 flex items-center justify-between">
        <span className="font-display text-sm uppercase">Look 01 · Editorial estructurado</span>
        <div className="flex gap-1">
          <span className="w-3.5 h-3.5 border border-[#FFFFFF] bg-[#FFFFFF]" />
          <span className="w-3.5 h-3.5 border border-[#FFFFFF] bg-[#0A0A0A]" />
          <span className="w-3.5 h-3.5 border border-[#FFFFFF] bg-[#0047AB]" />
        </div>
      </div>

      <div className="drafting-grid border-b-2 border-[#0A0A0A] p-4 grid grid-cols-3 gap-2">
        <div className="bg-[#FFFFFF] brutal-border p-2 text-center">
          <img
            src="/images/landing/denim-jacket-clean.jpg"
            alt="Chamarra denim oversized"
            className="w-full h-24 object-contain mx-auto"
          />
        </div>
        <div className="bg-[#FFFFFF] brutal-border p-2 text-center">
          <img
            src="/images/landing/tee-white.jpg"
            alt="Camiseta blanca boxy"
            className="w-full h-24 object-contain mx-auto"
          />
        </div>
        <div className="bg-[#FFFFFF] brutal-border p-2 text-center">
          <img
            src="/images/landing/boots-black.jpg"
            alt="Botín negro de piel"
            className="w-full h-24 object-contain mx-auto"
          />
        </div>
      </div>

      <div className="p-4 flex items-center justify-between gap-2 bg-[#ECECE8]">
        <span className="font-mono-tech text-[11px] font-bold uppercase">
          Pieza faltante sugerida
        </span>
        <span className="font-mono-tech text-[11px] font-bold uppercase text-[#0047AB]">
          Ir al Buscador →
        </span>
      </div>
    </div>
  );
}
