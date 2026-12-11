import { Upload } from "lucide-react";
import { type ChangeEvent, useRef, useState } from "react";
import { BrutalButton } from "../../components/ui/BrutalPrimitives";
import { ALLOWED_IMAGE_TYPES, MAX_UPLOAD_BYTES } from "../../constants";
import type { Garment } from "../../types/api";

interface UploadViewProps {
  onUploadFile: (
    file: File,
    onProgress: (step: string, progress: number) => void,
  ) => Promise<Garment>;
  onGoCloset: () => void;
}

function validateFile(file: File): string | null {
  if (file.size === 0) {
    return "El archivo seleccionado está vacío.";
  }
  if (file.size > MAX_UPLOAD_BYTES) {
    return "La imagen supera el límite de 8 MB.";
  }
  if (!ALLOWED_IMAGE_TYPES.includes(file.type)) {
    return "Usa formato JPG, PNG o WEBP.";
  }
  return null;
}

export function UploadView({
  onUploadFile,
  onGoCloset,
}: UploadViewProps) {
  const inputRef = useRef<HTMLInputElement | null>(null);
  const [status, setStatus] = useState<"idle" | "processing" | "completed" | "failed">("idle");
  const [stepLabel, setStepLabel] = useState<string>("Selecciona una fotografía para iniciar.");
  const [progress, setProgress] = useState<number>(0);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [createdGarment, setCreatedGarment] = useState<Garment | null>(null);

  async function runTask(executor: () => Promise<Garment>) {
    setStatus("processing");
    setErrorMsg(null);
    setCreatedGarment(null);
    setProgress(20);
    setStepLabel("Validando imagen de la prenda...");

    try {
      const garment = await executor();
      setStatus("completed");
      setProgress(100);
      setStepLabel("Prenda lista en el clóset.");
      setCreatedGarment(garment);
    } catch (err) {
      setStatus("failed");
      setProgress(0);
      setErrorMsg(err instanceof Error ? err.message : "No se pudo procesar la imagen.");
    }
  }

  function handleFileChange(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;

    const validationError = validateFile(file);
    if (validationError) {
      setStatus("failed");
      setErrorMsg(validationError);
      return;
    }

    void runTask(() =>
      onUploadFile(file, (step, pct) => {
        setStepLabel(step);
        setProgress(pct);
      }),
    );
  }

  const stepState = (threshold: number): string => {
    if (status === "completed" || progress >= threshold + 20) return "LISTO";
    if (status === "processing" && progress >= threshold) return "EN CURSO";
    return "PENDIENTE";
  };

  return (
    <section data-enter className="space-y-6">
      <div className="border-b-2 border-[#0A0A0A] pb-5">
        <p className="font-mono-tech text-xs uppercase tracking-wider text-[#555552]">
          Procesamiento automático · Wybie IA
        </p>
        <h1 className="font-display text-3xl md:text-4xl uppercase mt-1 leading-none">
          Ingesta de Prenda
        </h1>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-2 gap-6 items-start">
        <div className="brutal-card p-6 space-y-5">
          <div className="drafting-grid brutal-border border-dashed p-8 text-center space-y-3">
            <div className="w-14 h-14 mx-auto bg-[#0A0A0A] text-[#FFFFFF] flex items-center justify-center">
              <Upload className="w-6 h-6" />
            </div>
            <p className="font-display text-lg uppercase">Foto desde cámara o archivo</p>
            <p className="font-mono-tech text-xs text-[#555552]">
              JPG, PNG o WEBP · Máximo 8 MB
            </p>
          </div>

          <input
            ref={inputRef}
            type="file"
            accept="image/jpeg,image/png,image/webp"
            capture="environment"
            onChange={handleFileChange}
            className="hidden"
          />

          <BrutalButton
            variant="accent"
            className="w-full"
            disabled={status === "processing"}
            onClick={() => inputRef.current?.click()}
          >
            Elegir fotografía
          </BrutalButton>
        </div>

        <div className="brutal-card p-6 space-y-5">
          <div className="flex items-center justify-between border-b-2 border-[#0A0A0A] pb-3">
            <span className="font-mono-tech text-xs font-bold uppercase">
              Proceso de nuestra IA
            </span>
            <span
              className={`font-mono-tech text-xs font-bold uppercase px-2 py-0.5 brutal-border ${
                status === "processing"
                  ? "bg-[#0047AB] text-[#FFFFFF]"
                  : status === "completed"
                    ? "bg-[#0A0A0A] text-[#FFFFFF]"
                    : "bg-[#ECECE8] text-[#0A0A0A]"
              }`}
            >
              {status === "idle" && "EN ESPERA"}
              {status === "processing" && "PROCESANDO"}
              {status === "completed" && "COMPLETADO"}
              {status === "failed" && "ERROR"}
            </span>
          </div>

          <div className="space-y-1.5">
            <div className="flex justify-between font-mono-tech text-xs font-bold gap-2">
              <span>{errorMsg ?? stepLabel}</span>
              <span className="tabular-nums">{progress}%</span>
            </div>
            <div className="w-full h-4 bg-[#ECECE8] brutal-border overflow-hidden">
              <div
                className="h-full bg-[#0047AB]"
                style={{ width: `${progress}%` }}
              />
            </div>
          </div>

          <ol className="space-y-2.5 font-mono-tech text-xs">
            <li className="flex items-center justify-between p-2.5 bg-[#ECECE8] brutal-border">
              <span>1. Validar y guardar archivo</span>
              <span className="font-bold">{stepState(15)}</span>
            </li>
            <li className="flex items-center justify-between p-2.5 bg-[#ECECE8] brutal-border">
              <span>2. Quitar fondo automáticamente</span>
              <span className="font-bold">{stepState(35)}</span>
            </li>
            <li className="flex items-center justify-between p-2.5 bg-[#ECECE8] brutal-border">
              <span>3. Clasificar categoría y estilo</span>
              <span className="font-bold">{stepState(70)}</span>
            </li>
          </ol>

          <div className="min-h-[68px]">
            {createdGarment && (
              <div className="p-4 bg-[#0047AB] text-[#FFFFFF] brutal-border flex flex-wrap items-center justify-between gap-3">
                <div>
                  <div className="font-mono-tech text-xs uppercase font-bold opacity-90">
                    Prenda lista en el clóset
                  </div>
                  <div className="font-display text-base uppercase">
                    {createdGarment.name}
                  </div>
                </div>
                <BrutalButton variant="surface" onClick={onGoCloset}>
                  Ver en clóset
                </BrutalButton>
              </div>
            )}
          </div>
        </div>
      </div>
    </section>
  );
}
