import { memo, useEffect, useRef, useState } from "react";
import {
  Download,
  FolderOpen,
  Moon,
  PanelLeft,
  Pencil,
  Save,
  Sun,
} from "lucide-react";
import { BrandEmblem } from "./BrandEmblem";
import type { ThemeMode, WorkMode } from "../lib/types";

interface HeaderBarProps {
  presetName: string;
  onPresetNameChange: (name: string) => void;
  workMode: WorkMode;
  theme: ThemeMode;
  onToggleTheme: () => void;
  hasReference: boolean;
  sourceDrawerOpen: boolean;
  onToggleSourceDrawer: () => void;
  onOpenExport: () => void;
  onLoadRecipeJson: () => void;
  onSaveRecipeJson: () => void;
}

export const HeaderBar = memo(function HeaderBar({
  presetName,
  onPresetNameChange,
  workMode,
  theme,
  onToggleTheme,
  hasReference,
  sourceDrawerOpen,
  onToggleSourceDrawer,
  onOpenExport,
  onLoadRecipeJson,
  onSaveRecipeJson,
}: HeaderBarProps) {
  const [recipeMenuOpen, setRecipeMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!recipeMenuOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setRecipeMenuOpen(false);
      }
    };
    const onClickOutside = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setRecipeMenuOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("mousedown", onClickOutside);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("mousedown", onClickOutside);
    };
  }, [recipeMenuOpen]);

  return (
    <header
      className="flex items-center justify-between gap-3 px-4 shrink-0"
      style={{
        height: "var(--header-h)",
        background: "var(--bg-app)",
        borderBottom: "1px solid var(--border-subtle)",
      }}
    >
      <div className="flex items-center gap-2 shrink-0">
        <button
          type="button"
          onClick={onToggleSourceDrawer}
          aria-expanded={sourceDrawerOpen}
          aria-label="Buka panel sumber foto"
          className="mw-btn-ghost mw-drawer-toggle px-2"
        >
          <PanelLeft size={16} strokeWidth={1.5} aria-hidden="true" />
          <span>Sumber</span>
        </button>

        <div className="flex items-center gap-2">
          <BrandEmblem size={22} />
          <h1
            className="text-[15px] leading-[20px] font-semibold tracking-[-0.01em] select-none m-0"
            style={{ color: "var(--text-primary)" }}
          >
            MalingWarna
          </h1>
        </div>
      </div>

      <div className="flex items-center gap-3 min-w-0">
        <div className="mw-inline-title-wrap">
          <label htmlFor="header-preset-name" className="sr-only">
            Nama preset
          </label>
          <input
            id="header-preset-name"
            type="text"
            value={presetName}
            onChange={(e) => onPresetNameChange(e.target.value)}
            placeholder="Nama preset"
            className="mw-inline-title"
            maxLength={80}
          />
          <Pencil
            size={12}
            strokeWidth={1.5}
            aria-hidden="true"
            className="mw-inline-title-icon"
          />
        </div>

        <div
          role="status"
          aria-label={
            workMode === "matched"
              ? "Mode kerja: Banding Target"
              : "Mode kerja: Referensi"
          }
          className="mw-mode-strip"
        >
          <span
            data-active={workMode === "single" ? "true" : "false"}
            className="mw-mode-segment"
          >
            Referensi
          </span>
          <span
            data-active={workMode === "matched" ? "true" : "false"}
            className="mw-mode-segment"
          >
            Banding Target
          </span>
        </div>
      </div>

      <div className="flex items-center gap-1.5 shrink-0">
        <div ref={menuRef} className="relative">
          <button
            type="button"
            onClick={() => setRecipeMenuOpen((prev) => !prev)}
            aria-expanded={recipeMenuOpen}
            aria-haspopup="menu"
            className="mw-btn-ghost"
          >
            <FolderOpen size={16} strokeWidth={1.5} aria-hidden="true" />
            <span>Resep</span>
          </button>

          {recipeMenuOpen && (
            <div
              role="menu"
              aria-label="Menu resep JSON"
              className="absolute right-0 mt-1 w-[184px] rounded-[6px] p-1 z-30 flex flex-col gap-0.5"
              style={{
                background: "var(--bg-panel)",
                border: "1px solid var(--border-hairline)",
                boxShadow: "var(--shadow-hud)",
              }}
            >
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setRecipeMenuOpen(false);
                  onLoadRecipeJson();
                }}
                className="mw-menu-item"
              >
                <FolderOpen size={16} strokeWidth={1.5} aria-hidden="true" />
                <span>Buka Resep JSON</span>
              </button>
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setRecipeMenuOpen(false);
                  onSaveRecipeJson();
                }}
                className="mw-menu-item"
              >
                <Save size={16} strokeWidth={1.5} aria-hidden="true" />
                <span>Simpan Resep JSON</span>
              </button>
            </div>
          )}
        </div>

        <button
          type="button"
          onClick={onToggleTheme}
          aria-pressed={theme === "light"}
          aria-label={
            theme === "dark" ? "Ganti ke tema terang" : "Ganti ke tema gelap"
          }
          className="mw-btn-ghost"
        >
          {theme === "dark" ? (
            <>
              <Moon size={16} strokeWidth={1.5} aria-hidden="true" />
              <span>Gelap</span>
            </>
          ) : (
            <>
              <Sun size={16} strokeWidth={1.5} aria-hidden="true" />
              <span>Terang</span>
            </>
          )}
        </button>

        <span
          aria-hidden="true"
          className="w-[1px] h-[18px] mx-1 shrink-0"
          style={{ background: "var(--border-subtle)" }}
        />

        <button
          type="button"
          onClick={onOpenExport}
          disabled={!hasReference}
          title={
            hasReference
              ? "Ekspor preset .xmp, .cube, atau pasang ke Lightroom"
              : "Muat foto referensi terlebih dahulu"
          }
          className="mw-btn-primary h-[36px]"
        >
          <Download size={16} strokeWidth={1.5} aria-hidden="true" />
          <span>Ekspor</span>
        </button>
      </div>
    </header>
  );
});
