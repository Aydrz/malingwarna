import { memo, useState } from "react";
import type { DragEvent } from "react";
import {
  AlertCircle,
  Clock,
  ImagePlus,
  RefreshCw,
  Trash2,
} from "lucide-react";
import { formatDimensionsMeta, formatProxyMeta } from "../lib/defaults";
import type { HistoryEntry, LoadedImageMeta } from "../lib/types";

interface SourceDockProps {
  referenceMeta: LoadedImageMeta | null;
  referenceThumbUrl: string | null;
  targetMeta: LoadedImageMeta | null;
  targetThumbUrl: string | null;
  skinGuard: boolean;
  rawSafeWb: boolean;
  lockExposure: boolean;
  isAnalyzing: boolean;
  loadingMessage?: string | null;
  errorMessage: string | null;
  history: HistoryEntry[];
  fullWidth?: boolean;
  onPickReference: () => void;
  onDropReferenceFile: (file: File) => void;
  onPickTarget: () => void;
  onDropTargetFile: (file: File) => void;
  onClearTarget: () => void;
  onToggleSkinGuard: (next: boolean) => void;
  onToggleRawSafeWb: (next: boolean) => void;
  onToggleLockExposure: (next: boolean) => void;
  onReanalyze: () => void;
  onLoadHistory: (entry: HistoryEntry) => void;
}

interface SwitchRowProps {
  id: string;
  label: string;
  description: string;
  checked: boolean;
  onChange: (next: boolean) => void;
}

function SwitchRow({
  id,
  label,
  description,
  checked,
  onChange,
}: SwitchRowProps) {
  return (
    <div className="flex items-start justify-between gap-2 min-h-[34px] py-0.5">
      <div className="flex flex-col min-w-0">
        <label
          htmlFor={id}
          className="text-[12px] leading-[16px] font-medium"
          style={{ color: "var(--text-primary)" }}
        >
          {label}
        </label>
        <span
          className="text-[11px] leading-[15px] truncate"
          style={{ color: "var(--text-muted)" }}
          title={description}
        >
          {description}
        </span>
      </div>

      <button
        id={id}
        type="button"
        role="switch"
        aria-checked={checked}
        onClick={() => onChange(!checked)}
        className="relative shrink-0 w-[30px] h-[16px] rounded-[4px] p-[2px] border transition-colors mt-0.5"
        style={{
          background: checked ? "var(--accent-primary)" : "var(--bg-recessed)",
          borderColor: checked
            ? "var(--accent-primary)"
            : "var(--border-control)",
        }}
      >
        <span
          aria-hidden="true"
          className="block w-[10px] h-[10px] rounded-[2px] transition-transform"
          style={{
            background: checked
              ? "var(--accent-on-primary)"
              : "var(--text-secondary)",
            transform: checked ? "translateX(14px)" : "translateX(0px)",
          }}
        />
      </button>
    </div>
  );
}

function formatShortDate(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso.slice(0, 10);
  const dd = String(date.getDate()).padStart(2, "0");
  const mm = String(date.getMonth() + 1).padStart(2, "0");
  const hh = String(date.getHours()).padStart(2, "0");
  const mi = String(date.getMinutes()).padStart(2, "0");
  return `${dd}/${mm} ${hh}:${mi}`;
}

export const SourceDock = memo(function SourceDock({
  referenceMeta,
  referenceThumbUrl,
  targetMeta,
  targetThumbUrl,
  skinGuard,
  rawSafeWb,
  lockExposure,
  isAnalyzing,
  loadingMessage,
  errorMessage,
  history,
  fullWidth = false,
  onPickReference,
  onDropReferenceFile,
  onPickTarget,
  onDropTargetFile,
  onClearTarget,
  onToggleSkinGuard,
  onToggleRawSafeWb,
  onToggleLockExposure,
  onReanalyze,
  onLoadHistory,
}: SourceDockProps) {
  const [refDragOver, setRefDragOver] = useState(false);
  const [targetDragOver, setTargetDragOver] = useState(false);
  const referenceProxyLabel = referenceMeta
    ? formatProxyMeta(referenceMeta)
    : null;
  const targetProxyLabel = targetMeta ? formatProxyMeta(targetMeta) : null;

  const handleDrop = (
    event: DragEvent<HTMLElement>,
    kind: "reference" | "target"
  ) => {
    event.preventDefault();
    event.stopPropagation();
    if (kind === "reference") setRefDragOver(false);
    else setTargetDragOver(false);

    const file = event.dataTransfer.files?.[0];
    if (!file) return;
    if (kind === "reference") onDropReferenceFile(file);
    else onDropTargetFile(file);
  };

  return (
    <aside
      aria-label="Photo sources and analysis options"
      className="flex flex-col gap-4 px-4 py-3.5 h-full overflow-y-auto shrink-0 mw-scroll"
      style={{
        width: fullWidth ? "100%" : "var(--dock-w)",
        background: "var(--bg-panel)",
        borderRight: fullWidth ? "0" : "1px solid var(--border-subtle)",
      }}
    >
      <section className="flex flex-col gap-1.5">
        <div className="flex items-center justify-between gap-2">
          <h2
            className="text-[13px] leading-[18px] font-semibold m-0"
            style={{ color: "var(--text-primary)" }}
          >
            Reference Photo
          </h2>
          <button
            type="button"
            onClick={onPickReference}
            className="mw-btn-ghost mw-btn-ghost-accent h-[26px] px-1.5"
          >
            {referenceMeta ? "Replace" : "Browse"}
          </button>
        </div>

        {referenceMeta && referenceThumbUrl ? (
          <div
            onDragOver={(e) => {
              e.preventDefault();
              setRefDragOver(true);
            }}
            onDragLeave={() => setRefDragOver(false)}
            onDrop={(e) => handleDrop(e, "reference")}
            className="flex flex-col"
          >
            <img
              src={referenceThumbUrl}
              alt={`Reference photo ${referenceMeta.fileName}`}
              width={232}
              height={104}
              className="w-full h-[104px] object-cover rounded-[6px] block transition-colors"
              style={{
                border: refDragOver
                  ? "1px solid var(--signal-accent)"
                  : "1px solid var(--border-hairline)",
                background: "var(--bg-canvas)",
              }}
            />
            <div className="flex flex-col gap-0.5 pt-1.5 min-w-0">
              <span
                className="text-[12px] leading-[16px] font-medium truncate"
                style={{ color: "var(--text-primary)" }}
                title={referenceMeta.fileName}
              >
                {referenceMeta.fileName}
              </span>
              <span
                className="tabular-num text-[11px] leading-[15px]"
                style={{ color: "var(--text-muted)" }}
              >
                {formatDimensionsMeta(referenceMeta)}
              </span>
              {referenceProxyLabel && (
                <span
                  data-testid="reference-proxy-meta"
                  className="tabular-num text-[10px] leading-[14px]"
                  style={{ color: "var(--text-muted)" }}
                >
                  {referenceProxyLabel}
                </span>
              )}
            </div>
          </div>
        ) : (
          <button
            type="button"
            onClick={onPickReference}
            data-drag-over={refDragOver ? "true" : "false"}
            onDragOver={(e) => {
              e.preventDefault();
              setRefDragOver(true);
            }}
            onDragLeave={() => setRefDragOver(false)}
            onDrop={(e) => handleDrop(e, "reference")}
            className="mw-dropzone flex flex-col items-center justify-center gap-1 h-[112px] px-3 text-center"
          >
            <ImagePlus
              size={16}
              strokeWidth={1.5}
              aria-hidden="true"
              style={{ color: "var(--text-secondary)" }}
            />
            <span
              className="text-[12px] leading-[16px] font-medium"
              style={{ color: "var(--text-primary)" }}
            >
              Drop reference photo
            </span>
            <span
              className="text-[11px] leading-[15px]"
              style={{ color: "var(--text-muted)" }}
            >
              Click to browse or press Ctrl+V
            </span>
          </button>
        )}
      </section>

      <section className="flex flex-col gap-1.5">
        <div className="flex items-center justify-between gap-2">
          <h2
            className="text-[13px] leading-[18px] font-semibold m-0"
            style={{ color: "var(--text-primary)" }}
          >
            Target Photo
          </h2>
          {targetMeta ? (
            <button
              type="button"
              onClick={onClearTarget}
              className="mw-btn-ghost mw-btn-ghost-danger h-[26px] px-1.5"
            >
              <Trash2 size={14} strokeWidth={1.5} aria-hidden="true" />
              <span>Remove</span>
            </button>
          ) : (
            <button
              type="button"
              onClick={onPickTarget}
              className="mw-btn-ghost mw-btn-ghost-accent h-[26px] px-1.5"
            >
              Browse
            </button>
          )}
        </div>

        {targetMeta && targetThumbUrl ? (
          <div
            onDragOver={(e) => {
              e.preventDefault();
              setTargetDragOver(true);
            }}
            onDragLeave={() => setTargetDragOver(false)}
            onDrop={(e) => handleDrop(e, "target")}
            className="flex flex-col"
          >
            <img
              src={targetThumbUrl}
              alt={`Target photo ${targetMeta.fileName}`}
              width={232}
              height={104}
              className="w-full h-[104px] object-cover rounded-[6px] block transition-colors"
              style={{
                border: targetDragOver
                  ? "1px solid var(--signal-accent)"
                  : "1px solid var(--border-hairline)",
                background: "var(--bg-canvas)",
              }}
            />
            <div className="flex flex-col gap-0.5 pt-1.5 min-w-0">
              <span
                className="text-[12px] leading-[16px] font-medium truncate"
                style={{ color: "var(--text-primary)" }}
                title={targetMeta.fileName}
              >
                {targetMeta.fileName}
              </span>
              <span
                className="tabular-num text-[11px] leading-[15px]"
                style={{ color: "var(--text-muted)" }}
              >
                {formatDimensionsMeta(targetMeta)}
                {targetMeta.isRaw ? "  RAW" : ""}
              </span>
              {targetProxyLabel && (
                <span
                  data-testid="target-proxy-meta"
                  className="tabular-num text-[10px] leading-[14px]"
                  style={{ color: "var(--text-muted)" }}
                >
                  {targetProxyLabel}
                </span>
              )}
            </div>
          </div>
        ) : (
          <button
            type="button"
            onClick={onPickTarget}
            data-drag-over={targetDragOver ? "true" : "false"}
            onDragOver={(e) => {
              e.preventDefault();
              setTargetDragOver(true);
            }}
            onDragLeave={() => setTargetDragOver(false)}
            onDrop={(e) => handleDrop(e, "target")}
            className="mw-dropzone flex flex-col items-center justify-center gap-1 h-[92px] px-3 text-center"
          >
            <span
              className="text-[12px] leading-[16px] font-medium"
              style={{ color: "var(--text-primary)" }}
            >
              Add target photo
            </span>
            <span
              className="text-[11px] leading-[15px]"
              style={{ color: "var(--text-muted)" }}
            >
              JPG, PNG, WEBP, TIFF, or RAW
            </span>
          </button>
        )}
      </section>

      {isAnalyzing && (
        <div
          role="status"
          className="px-3 py-2 rounded-[6px] text-[12px] leading-[16px]"
          style={{
            background: "var(--accent-tint)",
            border: "1px solid var(--border-hairline)",
            color: "var(--text-primary)",
          }}
        >
          {loadingMessage || "Analyzing photo colors..."}
        </div>
      )}

      {errorMessage && (
        <div
          role="alert"
          className="flex items-start gap-2 px-3 py-2 rounded-[6px] text-[12px] leading-[16px]"
          style={{
            background: "var(--status-danger-bg)",
            border: "1px solid var(--status-danger)",
            color: "var(--status-danger)",
          }}
        >
          <AlertCircle
            size={16}
            strokeWidth={1.5}
            aria-hidden="true"
            className="shrink-0 mt-0.5"
          />
          <span>{errorMessage}</span>
        </div>
      )}

      <section
        className="flex flex-col gap-2 pt-3"
        style={{ borderTop: "1px solid var(--border-subtle)" }}
      >
        <SwitchRow
          id="toggle-skin-guard"
          label="Skin Guard"
          description="Keep natural skin tones"
          checked={skinGuard}
          onChange={onToggleSkinGuard}
        />
        <SwitchRow
          id="toggle-raw-safe-wb"
          label="RAW-Safe WB"
          description="Lock As Shot white balance"
          checked={rawSafeWb}
          onChange={onToggleRawSafeWb}
        />
        <SwitchRow
          id="toggle-lock-exposure"
          label="Match Exposure"
          description="Match reference brightness"
          checked={lockExposure}
          onChange={onToggleLockExposure}
        />

        <button
          type="button"
          onClick={onReanalyze}
          disabled={!referenceMeta || isAnalyzing}
          className="mw-btn-tonal w-full mt-1"
        >
          <RefreshCw size={15} strokeWidth={1.5} aria-hidden="true" />
          <span>Re-analyze</span>
        </button>
      </section>

      <section
        className="flex flex-col gap-1.5 pt-3 mt-auto"
        style={{ borderTop: "1px solid var(--border-subtle)" }}
      >
        <h2
          className="text-[12px] leading-[16px] font-semibold m-0"
          style={{ color: "var(--text-secondary)" }}
        >
          History
        </h2>

        {history.length === 0 ? (
          <p
            className="text-[11px] leading-[15px] m-0 py-1"
            style={{ color: "var(--text-muted)" }}
          >
            No saved presets yet
          </p>
        ) : (
          <ul className="list-none m-0 p-0 flex flex-col gap-0.5">
            {history.slice(0, 8).map((entry) => (
              <li key={entry.id}>
                <button
                  type="button"
                  onClick={() => onLoadHistory(entry)}
                  className="mw-history-row"
                >
                  <span className="text-[12px] leading-[16px] font-medium truncate">
                    {entry.presetName}
                  </span>
                  <span
                    className="tabular-num inline-flex items-center gap-1 text-[11px] leading-[14px] shrink-0"
                    style={{ color: "var(--text-muted)" }}
                  >
                    <Clock size={12} strokeWidth={1.5} aria-hidden="true" />
                    {formatShortDate(entry.savedAt)}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>
    </aside>
  );
});
