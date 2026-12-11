import { memo, useEffect, useRef } from "react";
import type { HTMLAttributes } from "react";
import {
  AlertCircle,
  CheckCircle2,
  Download,
  FolderOpen,
  Image as ImageIcon,
  Layers,
  Package,
  Save,
  X,
} from "lucide-react";
import { CAMERA_PROFILES, CUBE_SIZE_LABELS } from "../lib/defaults";
import type { CubeSize, PresetRecipe } from "../lib/types";

export interface ExportFeedback {
  kind: "success" | "error";
  message: string;
  folderPath?: string | null;
}

interface ExportDialogProps {
  open: boolean;
  recipe: PresetRecipe;
  cubeSize: CubeSize;
  isBusy: boolean;
  feedback: ExportFeedback | null;
  lightroomDetected: boolean;
  onClose: () => void;
  onUpdateRecipeMeta: (patch: {
    name?: string;
    group?: string;
    cameraProfile?: string;
  }) => void;
  onChangeCubeSize: (size: CubeSize) => void;
  onExportXmp: () => void;
  onExportCube: () => void;
  onExportBundle: () => void;
  onExportPreviewPng: () => void;
  onSaveRecipeJson: () => void;
  onLoadRecipeJson: () => void;
  onInstallToLightroom: () => void;
  onOpenFolder: (path: string) => void;
}

const CUBE_SIZES: CubeSize[] = [17, 33, 65];

type NativeDialogProps = HTMLAttributes<HTMLDialogElement> & {
  closedby?: "any" | "closerequest" | "none";
};

function ExportDialogImpl({
  open,
  recipe,
  cubeSize,
  isBusy,
  feedback,
  onClose,
  onUpdateRecipeMeta,
  onChangeCubeSize,
  onExportXmp,
  onExportCube,
  onExportBundle,
  onExportPreviewPng,
  onSaveRecipeJson,
  onLoadRecipeJson,
  onInstallToLightroom,
  onOpenFolder,
}: ExportDialogProps) {
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const nameInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    if (open) {
      if (!dialog.open) {
        if (typeof dialog.showModal === "function") {
          dialog.showModal();
        } else {
          dialog.setAttribute("open", "");
        }
      }
      nameInputRef.current?.focus();
    } else if (dialog.open) {
      if (typeof dialog.close === "function") {
        dialog.close();
      } else {
        dialog.removeAttribute("open");
      }
    }
  }, [open]);

  // Light-dismiss fallback only when the host WebView lacks native closedby="any"
  useEffect(() => {
    const dialog = dialogRef.current;
    if (!open || !dialog) return;
    if (
      typeof HTMLDialogElement !== "undefined" &&
      "closedBy" in HTMLDialogElement.prototype
    ) {
      return;
    }

    const isOutside = (e: PointerEvent) => {
      const rect = dialog.getBoundingClientRect();
      return (
        e.clientX < rect.left ||
        e.clientX > rect.right ||
        e.clientY < rect.top ||
        e.clientY > rect.bottom
      );
    };

    let pressedOutside = false;
    const onPointerDown = (e: PointerEvent) => {
      pressedOutside = isOutside(e);
    };
    const onPointerUp = (e: PointerEvent) => {
      if (pressedOutside && isOutside(e)) {
        if (typeof dialog.close === "function") {
          dialog.close();
        } else {
          onClose();
        }
      }
      pressedOutside = false;
    };

    dialog.addEventListener("pointerdown", onPointerDown);
    dialog.addEventListener("pointerup", onPointerUp);
    return () => {
      dialog.removeEventListener("pointerdown", onPointerDown);
      dialog.removeEventListener("pointerup", onPointerUp);
    };
  }, [open, onClose]);

  const groupLabel = recipe.group.trim() || "Malingwarna";
  const isNameValid = recipe.name.trim().length > 0;
  const dialogExtraProps: NativeDialogProps = { closedby: "any" };

  return (
    <dialog
      ref={dialogRef}
      {...dialogExtraProps}
      aria-labelledby="export-dialog-title"
      onClose={onClose}
      className="mw-dialog"
    >
      {open && (
      <div className="p-6 flex flex-col gap-5 overflow-y-auto mw-scroll">
        <div className="flex items-center justify-between gap-3">
          <h1
            id="export-dialog-title"
            className="text-[16px] leading-[22px] font-semibold tracking-[-0.01em] m-0"
            style={{ color: "var(--text-primary)" }}
          >
            Export Preset
          </h1>
          <button
            type="button"
            onClick={() => {
              const dialog = dialogRef.current;
              if (dialog && typeof dialog.close === "function" && dialog.open) {
                dialog.close();
              } else {
                onClose();
              }
            }}
            aria-label="Close export dialog"
            className="mw-btn-ghost w-[32px] h-[32px] p-0"
          >
            <X size={16} strokeWidth={1.5} aria-hidden="true" />
          </button>
        </div>

        <div className="flex flex-col gap-3">
          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-1">
              <label
                htmlFor="export-preset-name"
                className="text-[12px] leading-[16px] font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Preset name
              </label>
              <input
                ref={nameInputRef}
                id="export-preset-name"
                type="text"
                required
                autoFocus
                value={recipe.name}
                onChange={(e) => onUpdateRecipeMeta({ name: e.target.value })}
                placeholder="Preset name"
                className="mw-input w-full"
              />
            </div>

            <div className="flex flex-col gap-1">
              <label
                htmlFor="export-preset-group"
                className="text-[12px] leading-[16px] font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Preset group
              </label>
              <input
                id="export-preset-group"
                type="text"
                value={recipe.group}
                onChange={(e) => onUpdateRecipeMeta({ group: e.target.value })}
                placeholder="Malingwarna"
                className="mw-input w-full"
              />
            </div>
          </div>

          <div className="flex flex-col gap-1">
            <label
              htmlFor="export-camera-profile"
              className="text-[12px] leading-[16px] font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Camera profile
            </label>
            <select
              id="export-camera-profile"
              value={recipe.cameraProfile}
              onChange={(e) =>
                onUpdateRecipeMeta({ cameraProfile: e.target.value })
              }
              className="mw-input w-full"
            >
              {CAMERA_PROFILES.map((profile) => (
                <option key={profile} value={profile}>
                  {profile}
                </option>
              ))}
            </select>
          </div>
        </div>

        <div
          className="flex flex-col gap-3 pt-4"
          style={{ borderTop: "1px solid var(--border-subtle)" }}
        >
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-3">
              <span
                className="text-[12px] leading-[16px] font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                3D LUT Size
              </span>
              <div
                role="group"
                aria-label="3D LUT Size"
                className="mw-segmented"
              >
                {CUBE_SIZES.map((size) => (
                  <button
                    key={size}
                    type="button"
                    data-active={cubeSize === size ? "true" : "false"}
                    aria-pressed={cubeSize === size}
                    onClick={() => onChangeCubeSize(size)}
                    className="mw-segmented-btn tabular-num"
                  >
                    {size}
                  </button>
                ))}
              </div>
            </div>

            <span
              className="tabular-num text-[11px] leading-[15px]"
              style={{ color: "var(--text-muted)" }}
              data-testid="cube-size-points"
            >
              {CUBE_SIZE_LABELS[cubeSize]}
            </span>
          </div>

          <div className="grid grid-cols-2 gap-2">
            <button
              type="button"
              onClick={onExportXmp}
              disabled={isBusy || !isNameValid}
              className="mw-export-tile"
            >
              <Download
                size={16}
                strokeWidth={1.5}
                aria-hidden="true"
                className="shrink-0 mt-0.5"
                style={{ color: "var(--text-secondary)" }}
              />
              <span className="flex flex-col gap-0.5 min-w-0">
                <span className="text-[12px] leading-[16px] font-medium">
                  Export .xmp
                </span>
                <span
                  className="text-[11px] leading-[14px]"
                  style={{ color: "var(--text-muted)" }}
                >
                  Lightroom / ACR
                </span>
              </span>
            </button>

            <button
              type="button"
              onClick={onExportCube}
              disabled={isBusy || !isNameValid}
              className="mw-export-tile"
            >
              <Layers
                size={16}
                strokeWidth={1.5}
                aria-hidden="true"
                className="shrink-0 mt-0.5"
                style={{ color: "var(--text-secondary)" }}
              />
              <span className="flex flex-col gap-0.5 min-w-0">
                <span className="text-[12px] leading-[16px] font-medium">
                  Export .cube
                </span>
                <span
                  className="text-[11px] leading-[14px]"
                  style={{ color: "var(--text-muted)" }}
                >
                  Video 3D LUT
                </span>
              </span>
            </button>

            <button
              type="button"
              onClick={onExportBundle}
              disabled={isBusy || !isNameValid}
              className="mw-export-tile"
            >
              <Package
                size={16}
                strokeWidth={1.5}
                aria-hidden="true"
                className="shrink-0 mt-0.5"
                style={{ color: "var(--text-secondary)" }}
              />
              <span className="flex flex-col gap-0.5 min-w-0">
                <span className="text-[12px] leading-[16px] font-medium">
                  Export Bundle
                </span>
                <span
                  className="text-[11px] leading-[14px]"
                  style={{ color: "var(--text-muted)" }}
                >
                  .xmp + .cube files
                </span>
              </span>
            </button>

            <button
              type="button"
              onClick={onExportPreviewPng}
              disabled={isBusy || !isNameValid}
              className="mw-export-tile"
            >
              <ImageIcon
                size={16}
                strokeWidth={1.5}
                aria-hidden="true"
                className="shrink-0 mt-0.5"
                style={{ color: "var(--text-secondary)" }}
              />
              <span className="flex flex-col gap-0.5 min-w-0">
                <span className="text-[12px] leading-[16px] font-medium">
                  Save Comparison PNG
                </span>
                <span
                  className="text-[11px] leading-[14px]"
                  style={{ color: "var(--text-muted)" }}
                >
                  3-panel strip
                </span>
              </span>
            </button>
          </div>

          <div
            className="flex items-center gap-2 pt-3"
            style={{ borderTop: "1px solid var(--border-subtle)" }}
          >
            <button
              type="button"
              onClick={onSaveRecipeJson}
              disabled={isBusy}
              className="mw-btn-ghost flex-1"
            >
              <Save size={15} strokeWidth={1.5} aria-hidden="true" />
              <span>Save JSON Recipe</span>
            </button>
            <button
              type="button"
              onClick={onLoadRecipeJson}
              disabled={isBusy}
              className="mw-btn-ghost flex-1"
            >
              <FolderOpen size={15} strokeWidth={1.5} aria-hidden="true" />
              <span>Open JSON Recipe</span>
            </button>
          </div>
        </div>

        <div
          className="flex flex-col gap-2 pt-4"
          style={{ borderTop: "1px solid var(--border-subtle)" }}
        >
          <button
            type="button"
            onClick={onInstallToLightroom}
            disabled={isBusy || !isNameValid}
            className="mw-btn-primary w-full"
          >
            <span>Install to Lightroom</span>
          </button>

          <p
            className="text-[11px] leading-[15px] m-0"
            style={{ color: "var(--text-muted)" }}
          >
            Copied automatically to{" "}
            <span className="tabular-num">
              %APPDATA%\Adobe\CameraRaw\Settings\{groupLabel}\
            </span>
            .
          </p>
        </div>

        {feedback && (
          <div
            role={feedback.kind === "error" ? "alert" : "status"}
            className="flex items-start justify-between gap-3 px-3 py-2.5 rounded-[6px] text-[12px] leading-[18px]"
            style={{
              background:
                feedback.kind === "success"
                  ? "var(--status-positive-bg)"
                  : "var(--status-danger-bg)",
              border: `1px solid ${
                feedback.kind === "success"
                  ? "var(--status-positive)"
                  : "var(--status-danger)"
              }`,
              color:
                feedback.kind === "success"
                  ? "var(--status-positive)"
                  : "var(--status-danger)",
            }}
          >
            <div className="flex items-start gap-2 min-w-0">
              {feedback.kind === "success" ? (
                <CheckCircle2
                  size={16}
                  strokeWidth={1.5}
                  aria-hidden="true"
                  className="shrink-0 mt-0.5"
                />
              ) : (
                <AlertCircle
                  size={16}
                  strokeWidth={1.5}
                  aria-hidden="true"
                  className="shrink-0 mt-0.5"
                />
              )}
              <span className="break-words">{feedback.message}</span>
            </div>

            {feedback.folderPath && (
              <button
                type="button"
                onClick={() => onOpenFolder(feedback.folderPath!)}
                className="mw-btn-tonal shrink-0 h-[28px] px-2 text-[11px]"
              >
                Open Folder
              </button>
            )}
          </div>
        )}
      </div>
      )}
    </dialog>
  );
}

export const ExportDialog = memo(ExportDialogImpl, (prev, next) => {
  if (!prev.open && !next.open) return true;
  return (
    prev.open === next.open &&
    prev.recipe.name === next.recipe.name &&
    prev.recipe.group === next.recipe.group &&
    prev.recipe.cameraProfile === next.recipe.cameraProfile &&
    prev.cubeSize === next.cubeSize &&
    prev.isBusy === next.isBusy &&
    prev.feedback === next.feedback &&
    prev.lightroomDetected === next.lightroomDetected &&
    prev.onClose === next.onClose &&
    prev.onUpdateRecipeMeta === next.onUpdateRecipeMeta &&
    prev.onChangeCubeSize === next.onChangeCubeSize &&
    prev.onExportXmp === next.onExportXmp &&
    prev.onExportCube === next.onExportCube &&
    prev.onExportBundle === next.onExportBundle &&
    prev.onExportPreviewPng === next.onExportPreviewPng &&
    prev.onSaveRecipeJson === next.onSaveRecipeJson &&
    prev.onLoadRecipeJson === next.onLoadRecipeJson &&
    prev.onInstallToLightroom === next.onInstallToLightroom &&
    prev.onOpenFolder === next.onOpenFolder
  );
});
