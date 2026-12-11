import { useState } from "react";
import { ToastBanner } from "./components/ui/BrutalPrimitives";
import { AuthView } from "./features/auth/AuthView";
import { ClosetView } from "./features/closet/ClosetView";
import type { WorkspaceView } from "./features/landing/FeatureSections";
import { LandingView } from "./features/landing/LandingView";
import { OutfitsView } from "./features/outfits/OutfitsView";
import { ScoutView } from "./features/scout/ScoutView";
import { UploadView } from "./features/upload/UploadView";
import { type ActiveView, useWybieWorkspace } from "./hooks/useWybieWorkspace";

const DESKTOP_TABS: readonly { id: ActiveView; label: string }[] = [
  { id: "landing", label: "Inicio" },
  { id: "closet", label: "01 Clóset" },
  { id: "upload", label: "02 Subir prenda" },
  { id: "scout", label: "03 Buscador" },
  { id: "outfits", label: "04 Outfits" },
];

const MOBILE_TABS: readonly { id: WorkspaceView; label: string }[] = [
  { id: "closet", label: "Clóset" },
  { id: "upload", label: "Subir" },
  { id: "scout", label: "Buscar" },
  { id: "outfits", label: "Outfits" },
];

export function App() {
  const [scoutQuery, setScoutQuery] = useState<string>("");
  const [anchorId, setAnchorId] = useState<string | null>(null);
  const workspace = useWybieWorkspace();

  function handleUseInOutfit(garmentId: string) {
    setAnchorId(garmentId);
    workspace.navigateTo("outfits");
  }

  function handleJumpToScout(query: string) {
    setScoutQuery(query);
    workspace.navigateTo("scout");
  }

  function handleLogoutClick() {
    setScoutQuery("");
    setAnchorId(null);
    void workspace.handleLogout();
  }

  return (
    <div className="min-h-screen bg-[#FFFFFF] text-[#0A0A0A] flex flex-col">
      <a href="#contenido-principal" className="skip-link font-mono-tech font-bold uppercase">
        Saltar al contenido
      </a>

      <header className="sticky top-0 z-30 bg-[#FFFFFF] border-b-2 border-[#0A0A0A] px-4 md:px-6 py-3 flex items-center justify-between gap-4">
        <button
          type="button"
          onClick={() => workspace.navigateTo("landing")}
          aria-label="Volver al inicio de Wybie"
          className="flex items-center gap-3 text-left bg-transparent border-0 p-0 cursor-pointer"
        >
          <div className="w-9 h-9 bg-[#0A0A0A] text-[#FFFFFF] flex items-center justify-center font-display text-lg">
            W
          </div>
          <div>
            <div className="font-display text-xl leading-none">WYBIE</div>
            <div className="font-mono-tech text-[11px] uppercase tracking-wider text-[#555552]">
              Archivo de Clóset
            </div>
          </div>
        </button>

        <nav className="hidden lg:flex items-center gap-2" aria-label="Navegación principal">
          {DESKTOP_TABS.map((tab) => {
            const active = workspace.activeView === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                onClick={() => workspace.navigateTo(tab.id)}
                className={`brutal-btn px-3.5 py-2 font-mono-tech text-xs font-bold uppercase ${
                  active
                    ? "bg-[#0047AB] text-[#FFFFFF]"
                    : "bg-[#F7F7F5] text-[#0A0A0A]"
                }`}
              >
                {tab.label}
              </button>
            );
          })}
        </nav>

        <div className="flex items-center gap-2">
          {workspace.user ? (
            <>
              <span className="hidden sm:inline-flex items-center gap-2 font-mono-tech text-[11px] font-bold uppercase px-2.5 py-1.5 bg-[#F7F7F5] brutal-border max-w-[160px]">
                <span className="w-2 h-2 shrink-0 inline-block bg-[#0047AB]" />
                <span className="truncate">{workspace.user.name}</span>
              </span>
              <button
                type="button"
                onClick={handleLogoutClick}
                className="brutal-btn px-3 py-2 bg-[#F7F7F5] text-[#0A0A0A] font-mono-tech text-xs font-bold uppercase"
              >
                Salir
              </button>
            </>
          ) : (
            <button
              type="button"
              onClick={() => workspace.navigateTo("auth")}
              className={`brutal-btn px-3.5 py-2 font-mono-tech text-xs font-bold uppercase ${
                workspace.activeView === "auth"
                  ? "bg-[#0047AB] text-[#FFFFFF]"
                  : "bg-[#F7F7F5] text-[#0A0A0A]"
              }`}
            >
              Entrar
            </button>
          )}
        </div>
      </header>

      <main
        id="contenido-principal"
        className="flex-1 w-full max-w-6xl mx-auto px-4 md:px-6 pt-6 pb-24 lg:pb-12"
      >
        {workspace.activeView === "landing" && (
          <LandingView
            garmentCount={workspace.user ? workspace.garments.length : 0}
            onNavigate={(view) => workspace.navigateTo(view)}
          />
        )}

        {workspace.activeView === "auth" && (
          <AuthView
            loading={workspace.authPending}
            apiError={workspace.authError}
            hasPendingTarget={workspace.pendingView !== null}
            onLogin={workspace.handleLogin}
            onRegister={workspace.handleRegister}
            onClearError={workspace.clearAuthError}
            onCancel={() => workspace.navigateTo("landing")}
          />
        )}

        {workspace.user && workspace.activeView === "closet" && (
          <ClosetView
            garments={workspace.garments}
            onGoUpload={() => workspace.navigateTo("upload")}
            onRename={workspace.handleRename}
            onDelete={workspace.handleDelete}
            onUseInOutfit={handleUseInOutfit}
          />
        )}

        {workspace.user && workspace.activeView === "upload" && (
          <UploadView
            onUploadFile={workspace.handleUploadFile}
            onGoCloset={() => workspace.navigateTo("closet")}
          />
        )}

        {workspace.user && workspace.activeView === "scout" && (
          <ScoutView
            initialQuery={scoutQuery}
            onSearchTextOrLink={workspace.handleSearchTextOrLink}
            onSearchImage={workspace.handleSearchImage}
            onSaveToCloset={workspace.handleSaveScoutItem}
          />
        )}

        {workspace.user && workspace.activeView === "outfits" && (
          <OutfitsView
            garments={workspace.garments}
            outfits={workspace.outfits}
            initialAnchorId={anchorId}
            onGenerateOutfits={workspace.handleGenerateOutfits}
            onUploadReference={workspace.handleUploadReference}
            onJumpToScout={handleJumpToScout}
          />
        )}
      </main>

      <nav
        aria-label="Navegación móvil"
        className="lg:hidden fixed bottom-0 left-0 right-0 z-30 bg-[#FFFFFF] border-t-2 border-[#0A0A0A] grid grid-cols-4"
      >
        {MOBILE_TABS.map((tab) => {
          const active = workspace.activeView === tab.id;
          return (
            <button
              key={tab.id}
              type="button"
              onClick={() => workspace.navigateTo(tab.id)}
              className={`min-h-[48px] py-2 font-mono-tech text-[11px] font-bold uppercase border-r last:border-r-0 border-[#0A0A0A] cursor-pointer ${
                active
                  ? "bg-[#0047AB] text-[#FFFFFF]"
                  : "bg-[#F7F7F5] text-[#0A0A0A]"
              }`}
            >
              {tab.label}
            </button>
          );
        })}
      </nav>

      <ToastBanner message={workspace.toast} />
    </div>
  );
}
