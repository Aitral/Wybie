import type { ButtonHTMLAttributes, ReactNode } from "react";

type ButtonVariant = "accent" | "ink" | "surface" | "danger";

interface BrutalButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  children: ReactNode;
}

const VARIANT_CLASSES: Record<ButtonVariant, string> = {
  accent: "bg-[#0047AB] text-[#FFFFFF]",
  ink: "bg-[#0A0A0A] text-[#FFFFFF]",
  surface: "bg-[#F7F7F5] text-[#0A0A0A]",
  danger: "bg-[#C92A2A] text-[#FFFFFF]",
};

export function BrutalButton({
  variant = "surface",
  className = "",
  type = "button",
  children,
  ...rest
}: BrutalButtonProps) {
  return (
    <button
      type={type}
      className={`brutal-btn px-4 py-2 font-mono-tech text-xs font-bold uppercase inline-flex items-center justify-center gap-2 disabled:opacity-50 disabled:cursor-not-allowed ${VARIANT_CLASSES[variant]} ${className}`}
      {...rest}
    >
      {children}
    </button>
  );
}

export function ToastBanner({ message }: { message: string | null }) {
  if (!message) return null;

  return (
    <div
      role="status"
      aria-live="polite"
      className="fixed bottom-20 md:bottom-6 right-4 md:right-6 z-50 bg-[#0A0A0A] text-[#FFFFFF] border-2 border-[#0047AB] brutal-shadow px-4 py-3 font-mono-tech text-xs font-bold uppercase max-w-xs"
    >
      {message}
    </div>
  );
}

export function EmptyState({
  title,
  description,
  action,
}: {
  title: string;
  description: string;
  action?: ReactNode;
}) {
  return (
    <div className="brutal-card p-8 text-center space-y-4">
      <h2 className="font-display text-xl uppercase">{title}</h2>
      <p className="font-mono-tech text-xs text-[#555552] max-w-md mx-auto">
        {description}
      </p>
      {action && <div className="pt-2">{action}</div>}
    </div>
  );
}
