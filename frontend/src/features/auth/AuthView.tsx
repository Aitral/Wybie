import { ArrowRight, Lock, UserPlus } from "lucide-react";
import { type FormEvent, useState } from "react";
import { BrutalButton } from "../../components/ui/BrutalPrimitives";
import type { LoginRequest, RegisterRequest } from "../../types/auth";

type AuthMode = "login" | "register";

interface AuthViewProps {
  loading: boolean;
  apiError: string | null;
  hasPendingTarget: boolean;
  onLogin: (payload: LoginRequest) => Promise<void>;
  onRegister: (payload: RegisterRequest) => Promise<void>;
  onClearError: () => void;
  onCancel: () => void;
}

const MIN_NAME_LENGTH = 2;
const MIN_PASSWORD_LENGTH = 6;
const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

function validateAuthFields(
  mode: AuthMode,
  name: string,
  email: string,
  password: string,
): string | null {
  if (mode === "register" && name.trim().length < MIN_NAME_LENGTH) {
    return "Ingresa tu nombre completo (mínimo 2 caracteres).";
  }
  if (!EMAIL_PATTERN.test(email.trim())) {
    return "Ingresa un correo electrónico válido.";
  }
  if (password.length < MIN_PASSWORD_LENGTH) {
    return `La contraseña debe tener al menos ${MIN_PASSWORD_LENGTH} caracteres.`;
  }
  return null;
}

export function AuthView({
  loading,
  apiError,
  hasPendingTarget,
  onLogin,
  onRegister,
  onClearError,
  onCancel,
}: AuthViewProps) {
  const [mode, setMode] = useState<AuthMode>("login");
  const [name, setName] = useState<string>("");
  const [email, setEmail] = useState<string>("");
  const [password, setPassword] = useState<string>("");
  const [localError, setLocalError] = useState<string | null>(null);

  const visibleError = localError ?? apiError;

  function switchMode(nextMode: AuthMode) {
    setMode(nextMode);
    setLocalError(null);
    onClearError();
  }

  function handleFieldChange(setter: (value: string) => void, value: string) {
    setter(value);
    if (localError) setLocalError(null);
    if (apiError) onClearError();
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const validationError = validateAuthFields(mode, name, email, password);
    if (validationError) {
      setLocalError(validationError);
      return;
    }

    setLocalError(null);
    const normalizedEmail = email.trim().toLowerCase();
    if (mode === "login") {
      await onLogin({ email: normalizedEmail, password });
      return;
    }
    await onRegister({ name: name.trim(), email: normalizedEmail, password });
  }

  return (
    <section data-enter className="max-w-lg mx-auto py-4 space-y-6">
      <div className="border-b-2 border-[#0A0A0A] pb-4">
        <p className="font-mono-tech text-xs uppercase tracking-wider text-[#0047AB] font-bold">
          Cuenta personal · Wybie IA
        </p>
        <h1 className="font-display text-3xl md:text-4xl uppercase mt-1 leading-none">
          {mode === "login" ? "Iniciar sesión" : "Crear cuenta"}
        </h1>
        {hasPendingTarget && (
          <p className="font-mono-tech text-xs text-[#555552] mt-2">
            Accede con tu cuenta para abrir tu clóset y guardar tus prendas.
          </p>
        )}
      </div>

      <div className="brutal-card p-6 space-y-5 bg-[#F7F7F5]">
        <div className="grid grid-cols-2 gap-2" role="tablist" aria-label="Modo de acceso">
          <button
            type="button"
            role="tab"
            aria-selected={mode === "login"}
            disabled={loading}
            onClick={() => switchMode("login")}
            className={`brutal-btn px-3 py-2 font-mono-tech text-xs font-bold uppercase ${
              mode === "login" ? "bg-[#0047AB] text-[#FFFFFF]" : "bg-[#FFFFFF] text-[#0A0A0A]"
            }`}
          >
            Iniciar sesión
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={mode === "register"}
            disabled={loading}
            onClick={() => switchMode("register")}
            className={`brutal-btn px-3 py-2 font-mono-tech text-xs font-bold uppercase ${
              mode === "register" ? "bg-[#0047AB] text-[#FFFFFF]" : "bg-[#FFFFFF] text-[#0A0A0A]"
            }`}
          >
            Crear cuenta
          </button>
        </div>

        {visibleError && (
          <div
            role="alert"
            aria-live="assertive"
            className="border-2 border-[#C92A2A] bg-[#FFFFFF] text-[#C92A2A] px-3 py-2.5 font-mono-tech text-xs font-bold"
          >
            {visibleError}
          </div>
        )}

        <form onSubmit={(e) => void handleSubmit(e)} noValidate className="space-y-4">
          {mode === "register" && (
            <label className="block space-y-1.5">
              <span className="font-mono-tech text-xs font-bold uppercase">Nombre</span>
              <input
                type="text"
                name="name"
                autoComplete="name"
                disabled={loading}
                value={name}
                onChange={(e) => handleFieldChange(setName, e.target.value)}
                placeholder="Tu nombre"
                className="brutal-input font-mono-tech text-sm"
              />
            </label>
          )}

          <label className="block space-y-1.5">
            <span className="font-mono-tech text-xs font-bold uppercase">
              Correo electrónico
            </span>
            <input
              type="email"
              name="email"
              autoComplete="email"
              disabled={loading}
              value={email}
              onChange={(e) => handleFieldChange(setEmail, e.target.value)}
              placeholder="nombre@correo.com"
              className="brutal-input font-mono-tech text-sm"
            />
          </label>

          <label className="block space-y-1.5">
            <span className="font-mono-tech text-xs font-bold uppercase">Contraseña</span>
            <input
              type="password"
              name="password"
              autoComplete={mode === "login" ? "current-password" : "new-password"}
              disabled={loading}
              value={password}
              onChange={(e) => handleFieldChange(setPassword, e.target.value)}
              placeholder={`Mínimo ${MIN_PASSWORD_LENGTH} caracteres`}
              className="brutal-input font-mono-tech text-sm"
            />
          </label>

          <div className="pt-2 flex flex-col sm:flex-row gap-3">
            <BrutalButton type="submit" variant="accent" disabled={loading} className="flex-1">
              {mode === "login" ? <Lock className="w-4 h-4" /> : <UserPlus className="w-4 h-4" />}
              {loading
                ? mode === "login"
                  ? "Ingresando..."
                  : "Creando cuenta..."
                : mode === "login"
                  ? "Entrar a mi clóset"
                  : "Crear mi cuenta"}
              {!loading && <ArrowRight className="w-4 h-4" />}
            </BrutalButton>
            <BrutalButton variant="surface" disabled={loading} onClick={onCancel}>
              Volver
            </BrutalButton>
          </div>
        </form>
      </div>
    </section>
  );
}
