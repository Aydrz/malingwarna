import { memo, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type {
  CSSProperties,
  DragEvent,
  KeyboardEvent as ReactKeyboardEvent,
  PointerEvent,
} from "react";
import { ImagePlus, MoveHorizontal } from "lucide-react";
import { BrandEmblem } from "./BrandEmblem";
import type {
  PreviewFrame,
  PreviewLayoutMode,
  PreviewZoomMode,
  WorkMode,
} from "../lib/types";

interface PreviewCanvasProps {
  workMode: WorkMode;
  referenceUrl: string | null;
  beforeUrl: string | null;
  afterFrame: PreviewFrame | null;
  previewSize: { width: number; height: number } | null;
  isRenderingSlow: boolean;
  onPickReference: () => void;
  onDropReferenceFile: (file: File) => void;
}

interface AfterFrameCanvasProps {
  frame: PreviewFrame;
  label: string;
  className: string;
  style?: CSSProperties;
}

const AfterFrameCanvas = memo(function AfterFrameCanvas({
  frame,
  label,
  className,
  style,
}: AfterFrameCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useLayoutEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    if (canvas.width !== frame.width) canvas.width = frame.width;
    if (canvas.height !== frame.height) canvas.height = frame.height;
    if (typeof ImageData === "undefined") return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.putImageData(new ImageData(frame.rgba, frame.width, frame.height), 0, 0);
  }, [frame]);

  return (
    <canvas
      ref={canvasRef}
      width={frame.width}
      height={frame.height}
      role="img"
      aria-label={label}
      data-testid="preview-after-canvas"
      data-quality={frame.quality}
      className={className}
      style={style}
    />
  );
});

export const PreviewCanvas = memo(function PreviewCanvas({
  workMode,
  referenceUrl,
  beforeUrl,
  afterFrame,
  previewSize,
  isRenderingSlow,
  onPickReference,
  onDropReferenceFile,
}: PreviewCanvasProps) {
  const [layoutMode, setLayoutMode] = useState<PreviewLayoutMode>("split");
  const [zoomMode, setZoomMode] = useState<PreviewZoomMode>("fit");
  const [splitPercent, setSplitPercent] = useState<number>(50);
  const [isPeekingOriginal, setIsPeekingOriginal] = useState<boolean>(false);
  const [panOffset, setPanOffset] = useState<{ x: number; y: number }>({
    x: 0,
    y: 0,
  });
  const [stageDragOver, setStageDragOver] = useState(false);

  const splitFrameRef = useRef<HTMLDivElement | null>(null);
  const isDraggingDividerRef = useRef(false);
  const panStartRef = useRef<{
    clientX: number;
    clientY: number;
    originX: number;
    originY: number;
  } | null>(null);

  const hasImage = Boolean(beforeUrl || referenceUrl);
  const effectiveBefore = beforeUrl ?? referenceUrl;
  const displayWidth = previewSize?.width ?? afterFrame?.width;
  const displayHeight = previewSize?.height ?? afterFrame?.height;

  useEffect(() => {
    const isTypingTarget = (target: EventTarget | null) => {
      if (!(target instanceof HTMLElement)) return false;
      const tag = target.tagName;
      return (
        tag === "INPUT" ||
        tag === "TEXTAREA" ||
        tag === "SELECT" ||
        target.isContentEditable
      );
    };

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.code === "Space" && !e.repeat && hasImage && !isTypingTarget(e.target)) {
        e.preventDefault();
        setIsPeekingOriginal(true);
      }
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (e.code === "Space") {
        setIsPeekingOriginal(false);
      }
    };
    const onBlur = () => setIsPeekingOriginal(false);

    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("blur", onBlur);
    };
  }, [hasImage]);

  const updateSplitFromClientX = useCallback((clientX: number) => {
    const rect = splitFrameRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0) return;
    const pct = ((clientX - rect.left) / rect.width) * 100;
    setSplitPercent(Math.max(0, Math.min(100, pct)));
  }, []);

  const handleDividerPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    e.stopPropagation();
    isDraggingDividerRef.current = true;
    updateSplitFromClientX(e.clientX);
    if (e.currentTarget.setPointerCapture) {
      try {
        e.currentTarget.setPointerCapture(e.pointerId);
      } catch {
        // jsdom does not implement pointer capture
      }
    }
  };

  const handleDividerPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    if (!isDraggingDividerRef.current) return;
    e.stopPropagation();
    updateSplitFromClientX(e.clientX);
  };

  const handleDividerPointerUp = (e: PointerEvent<HTMLDivElement>) => {
    if (!isDraggingDividerRef.current) return;
    isDraggingDividerRef.current = false;
    if (e.currentTarget.releasePointerCapture) {
      try {
        e.currentTarget.releasePointerCapture(e.pointerId);
      } catch {
        // jsdom does not implement pointer capture
      }
    }
  };

  const handleDividerKeyDown = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    const step = e.shiftKey ? 10 : 2;
    if (e.key === "ArrowLeft") {
      e.preventDefault();
      setSplitPercent((prev) => Math.max(0, prev - step));
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      setSplitPercent((prev) => Math.min(100, prev + step));
    } else if (e.key === "Home") {
      e.preventDefault();
      setSplitPercent(0);
    } else if (e.key === "End") {
      e.preventDefault();
      setSplitPercent(100);
    }
  };

  const handlePanPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    if (zoomMode !== "100" || isDraggingDividerRef.current) return;
    panStartRef.current = {
      clientX: e.clientX,
      clientY: e.clientY,
      originX: panOffset.x,
      originY: panOffset.y,
    };
  };

  const handlePanPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    if (!panStartRef.current) return;
    const dx = e.clientX - panStartRef.current.clientX;
    const dy = e.clientY - panStartRef.current.clientY;
    setPanOffset({
      x: panStartRef.current.originX + dx,
      y: panStartRef.current.originY + dy,
    });
  };

  const handlePanPointerUp = () => {
    panStartRef.current = null;
  };

  const handleStageDrop = (e: DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    setStageDragOver(false);
    const file = e.dataTransfer.files?.[0];
    if (file) {
      onDropReferenceFile(file);
    }
  };

  const panels: Array<{
    title: string;
    src: string | null;
    useAfterCanvas?: boolean;
  }> =
    workMode === "matched"
      ? [
          { title: "Referensi", src: referenceUrl },
          { title: "Sebelum", src: effectiveBefore },
          {
            title: isPeekingOriginal ? "Foto asli" : "Sesudah",
            src: effectiveBefore,
            useAfterCanvas: !isPeekingOriginal && Boolean(afterFrame),
          },
        ]
      : [
          { title: "Referensi", src: referenceUrl },
          {
            title: isPeekingOriginal ? "Foto asli" : "Hasil Preset",
            src: effectiveBefore,
            useAfterCanvas: !isPeekingOriginal && Boolean(afterFrame),
          },
        ];

  return (
    <main
      aria-label="Kanvas pratinjau warna"
      className="flex-1 min-w-0 flex flex-col h-full overflow-hidden"
      style={{ background: "var(--bg-canvas)" }}
    >
      <div
        onDragOver={(e) => {
          e.preventDefault();
          setStageDragOver(true);
        }}
        onDragLeave={() => setStageDragOver(false)}
        onDrop={handleStageDrop}
        className="mw-canvas-stage flex-1 min-h-0 p-4 flex items-center justify-center relative overflow-auto mw-scroll"
        style={{
          outline: stageDragOver ? "2px dashed var(--signal-accent)" : "none",
          outlineOffset: "-8px",
        }}
      >
        {!hasImage ? (
          <div className="w-full max-w-[340px] flex flex-col items-center text-center gap-3.5">
            <div
              className="w-[48px] h-[48px] rounded-[8px] flex items-center justify-center"
              style={{
                background: "var(--bg-panel)",
                border: "1px solid var(--border-subtle)",
              }}
            >
              <div className="opacity-[0.88] flex">
                <BrandEmblem size={32} />
              </div>
            </div>

            <div className="flex flex-col gap-1.5">
              <h2
                className="text-[15px] leading-[22px] font-semibold m-0"
                style={{ color: "var(--text-primary)" }}
              >
                Mulai dari satu foto referensi
              </h2>
              <p
                className="text-[12px] leading-[18px] m-0"
                style={{ color: "var(--text-secondary)" }}
              >
                Tarik foto ke area ini untuk mengekstrak preset Lightroom dan 3D
                LUT.
              </p>
            </div>

            <button
              type="button"
              onClick={onPickReference}
              className="mw-btn-primary px-5"
            >
              <ImagePlus size={16} strokeWidth={1.5} aria-hidden="true" />
              <span>Pilih Foto Referensi</span>
            </button>

            <div
              className="flex items-center gap-2 text-[11px] leading-[15px]"
              style={{ color: "var(--text-muted)" }}
            >
              <span>Atau tempel clipboard dengan</span>
              <kbd className="keycap">Ctrl+V</kbd>
            </div>
          </div>
        ) : layoutMode === "split" ? (
          <div
            ref={splitFrameRef}
            onPointerDown={handlePanPointerDown}
            onPointerMove={handlePanPointerMove}
            onPointerUp={handlePanPointerUp}
            onPointerCancel={handlePanPointerUp}
            onDoubleClick={() => setPanOffset({ x: 0, y: 0 })}
            className="relative flex items-center justify-center select-none overflow-hidden rounded-[6px]"
            style={{
              maxWidth: "100%",
              maxHeight: "100%",
              width: zoomMode === "100" ? "100%" : "auto",
              height: zoomMode === "100" ? "100%" : "auto",
              border: "1px solid var(--border-subtle)",
              cursor: zoomMode === "100" ? "grab" : "default",
            }}
            data-testid="preview-split-stage"
          >
            {/* Before image anchors exact layout box so 720p fast and 1080p sharp frames never shift */}
            <img
              src={effectiveBefore ?? ""}
              alt="Foto sebelum grading"
              draggable={false}
              className={
                zoomMode === "fit"
                  ? "block max-w-full max-h-[calc(100dvh-132px)] object-contain"
                  : "block max-w-none shrink-0"
              }
              style={
                zoomMode === "100"
                  ? {
                      width: displayWidth,
                      height: displayHeight,
                      transform: `translate(${panOffset.x}px, ${panOffset.y}px)`,
                    }
                  : undefined
              }
            />

            {afterFrame && (
              <div
                className="absolute inset-0 flex items-center justify-center overflow-hidden pointer-events-none"
                style={{
                  clipPath: `inset(0 0 0 ${splitPercent}%)`,
                  visibility: isPeekingOriginal ? "hidden" : "visible",
                }}
              >
                <AfterFrameCanvas
                  frame={afterFrame}
                  label="Pratinjau hasil preset"
                  className={
                    zoomMode === "fit"
                      ? "block w-full h-full"
                      : "block max-w-none shrink-0"
                  }
                  style={
                    zoomMode === "100"
                      ? {
                          width: displayWidth,
                          height: displayHeight,
                          transform: `translate(${panOffset.x}px, ${panOffset.y}px)`,
                        }
                      : undefined
                  }
                />
              </div>
            )}

            {!isPeekingOriginal ? (
              <>
                <span
                  className="absolute top-3 left-3 px-2 py-[3px] rounded-[4px] text-[11px] leading-[14px] font-medium pointer-events-none"
                  style={{
                    background: "var(--bg-hud-scrim)",
                    color: "#f3f2ef",
                  }}
                >
                  Sebelum
                </span>
                <span
                  className="absolute top-3 right-3 px-2 py-[3px] rounded-[4px] text-[11px] leading-[14px] font-medium pointer-events-none"
                  style={{
                    background: "var(--bg-hud-scrim)",
                    color: "#f3f2ef",
                  }}
                >
                  Sesudah
                </span>
              </>
            ) : (
              <span
                role="status"
                className="absolute top-3 left-1/2 -translate-x-1/2 px-2.5 py-1 rounded-[4px] text-[11px] leading-[14px] font-medium pointer-events-none"
                style={{
                  background: "var(--bg-hud-scrim)",
                  color: "#f3f2ef",
                  border: "1px solid var(--signal-accent)",
                }}
              >
                Foto asli
              </span>
            )}

            {!isPeekingOriginal && (
              <div
                role="slider"
                tabIndex={0}
                aria-label="Posisi garis pemisah sebelum dan sesudah"
                aria-valuemin={0}
                aria-valuemax={100}
                aria-valuenow={Math.round(splitPercent)}
                onPointerDown={handleDividerPointerDown}
                onPointerMove={handleDividerPointerMove}
                onPointerUp={handleDividerPointerUp}
                onPointerCancel={handleDividerPointerUp}
                onKeyDown={handleDividerKeyDown}
                data-testid="split-divider-handle"
                className="absolute top-0 bottom-0 -translate-x-1/2 w-[28px] flex items-center justify-center"
                style={{
                  left: `${splitPercent}%`,
                  cursor: "ew-resize",
                }}
              >
                <div
                  aria-hidden="true"
                  className="w-[1px] h-full"
                  style={{
                    background: "#ffffff",
                    boxShadow: "0 0 2px rgba(0, 0, 0, 0.85)",
                  }}
                />
                <div
                  aria-hidden="true"
                  className="absolute w-[28px] h-[28px] rounded-[6px] flex items-center justify-center"
                  style={{
                    background: "var(--bg-hud-scrim)",
                    border: "1.5px solid var(--signal-accent)",
                    boxShadow: "var(--shadow-hud)",
                    color: "#ffffff",
                  }}
                >
                  <MoveHorizontal size={14} strokeWidth={1.5} />
                </div>
              </div>
            )}
          </div>
        ) : (
          <div
            className="mw-contact-grid max-h-full my-auto"
            data-cols={panels.length}
            data-testid="preview-multipanel-stage"
          >
            {panels.map((panel) => (
              <figure
                key={panel.title}
                className="m-0 flex flex-col rounded-[6px] overflow-hidden"
                style={{
                  background: "var(--bg-panel)",
                  border: "1px solid var(--border-subtle)",
                }}
              >
                <figcaption
                  className="h-[24px] px-2.5 flex items-center shrink-0 text-[11px] leading-[15px] font-medium"
                  style={{
                    borderBottom: "1px solid var(--border-subtle)",
                    color: "var(--text-secondary)",
                  }}
                >
                  {panel.title}
                </figcaption>
                {panel.useAfterCanvas && afterFrame ? (
                  <AfterFrameCanvas
                    frame={afterFrame}
                    label={panel.title}
                    className="block w-full h-auto max-h-[calc(100dvh-168px)] object-contain"
                    style={{
                      background: "var(--bg-canvas)",
                      aspectRatio:
                        displayWidth && displayHeight
                          ? `${displayWidth} / ${displayHeight}`
                          : undefined,
                    }}
                  />
                ) : (
                  panel.src && (
                    <img
                      src={panel.src}
                      alt={panel.title}
                      className="block w-full h-auto max-h-[calc(100dvh-168px)] object-contain"
                      style={{ background: "var(--bg-canvas)" }}
                    />
                  )
                )}
              </figure>
            ))}
          </div>
        )}
      </div>

      <div
        className="h-[44px] px-4 flex items-center justify-between gap-3 shrink-0"
        style={{
          background: "var(--bg-app)",
          borderTop: "1px solid var(--border-subtle)",
        }}
      >
        <div className="flex items-center gap-2">
          <div
            role="group"
            aria-label="Mode tampilan pratinjau"
            className="mw-segmented"
          >
            <button
              type="button"
              data-active={layoutMode === "split" ? "true" : "false"}
              aria-pressed={layoutMode === "split"}
              onClick={() => setLayoutMode("split")}
              disabled={!hasImage}
              className="mw-segmented-btn"
            >
              Split
            </button>
            <button
              type="button"
              data-active={layoutMode === "three-panel" ? "true" : "false"}
              aria-pressed={layoutMode === "three-panel"}
              onClick={() => setLayoutMode("three-panel")}
              disabled={!hasImage}
              className="mw-segmented-btn"
            >
              3 Panel
            </button>
          </div>

          <div
            role="group"
            aria-label="Skala pratinjau"
            className="mw-segmented"
          >
            <button
              type="button"
              data-active={zoomMode === "fit" ? "true" : "false"}
              aria-pressed={zoomMode === "fit"}
              onClick={() => {
                setZoomMode("fit");
                setPanOffset({ x: 0, y: 0 });
              }}
              disabled={!hasImage || layoutMode !== "split"}
              className="mw-segmented-btn"
            >
              Fit
            </button>
            <button
              type="button"
              data-active={zoomMode === "100" ? "true" : "false"}
              aria-pressed={zoomMode === "100"}
              onClick={() => setZoomMode("100")}
              disabled={!hasImage || layoutMode !== "split"}
              className="mw-segmented-btn tabular-num"
            >
              100%
            </button>
          </div>
        </div>

        <div className="flex items-center gap-3">
          {isRenderingSlow && (
            <span
              role="status"
              className="text-[11px] leading-[15px]"
              style={{ color: "var(--signal-accent)" }}
            >
              Merender...
            </span>
          )}
          <div
            className="flex items-center gap-1.5 text-[11px] leading-[15px]"
            style={{ color: "var(--text-muted)" }}
          >
            <kbd className="keycap">Space</kbd>
            <span>Tahan lihat asli</span>
          </div>
        </div>
      </div>
    </main>
  );
});
