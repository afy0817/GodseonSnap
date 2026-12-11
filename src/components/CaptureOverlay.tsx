import { useCallback, useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { CloseIcon, RecordDotIcon, RegionIcon, WindowCaptureIcon } from "./Icons";
import {
  clamp,
  clampLoupeZoom,
  hitTestWindow,
  normalizeRect,
  nudgeRect,
  resizeRectByDelta,
  rgbToHex,
  shouldShowOverlayToolbar,
  type PixelRect,
} from "../overlayMath";
import type { OverlayBootstrap, OverlayMode, WindowOverlayRect } from "../types";
import type { UiMessages } from "../i18n";
import { useWindowMessages } from "../useLocale";

interface CaptureOverlayProps {
  monitorId: number;
}

type DragState = { kind: "create"; startX: number; startY: number };

const LOUPE_SIZE = 144;

function samplePixelColor(
  sourceCanvas: HTMLCanvasElement | null,
  probeCtx: CanvasRenderingContext2D | null,
  x: number,
  y: number,
): { hex: string; rgb: string } {
  if (!sourceCanvas || !probeCtx || sourceCanvas.width === 0 || sourceCanvas.height === 0) {
    return { hex: "#000000", rgb: "rgb(0, 0, 0)" };
  }
  const px = clamp(Math.floor(x), 0, sourceCanvas.width - 1);
  const py = clamp(Math.floor(y), 0, sourceCanvas.height - 1);
  probeCtx.drawImage(sourceCanvas, px, py, 1, 1, 0, 0, 1, 1);
  const pixel = probeCtx.getImageData(0, 0, 1, 1).data;
  const r = pixel[0];
  const g = pixel[1];
  const b = pixel[2];
  return { hex: rgbToHex(r, g, b), rgb: `rgb(${r}, ${g}, ${b})` };
}

function renderLoupeCanvas(
  loupeCanvas: HTMLCanvasElement,
  sourceCanvas: HTMLCanvasElement,
  pixelX: number,
  pixelY: number,
  zoom: number,
): void {
  const ctx = loupeCanvas.getContext("2d");
  if (!ctx) return;

  const sampleSpan = Math.max(5, Math.floor(LOUPE_SIZE / zoom));
  const half = Math.floor(sampleSpan / 2);
  const srcX = Math.floor(pixelX) - half;
  const srcY = Math.floor(pixelY) - half;

  ctx.imageSmoothingEnabled = false;
  ctx.fillStyle = "#111317";
  ctx.fillRect(0, 0, LOUPE_SIZE, LOUPE_SIZE);
  ctx.drawImage(sourceCanvas, srcX, srcY, sampleSpan, sampleSpan, 0, 0, LOUPE_SIZE, LOUPE_SIZE);

  const cellSize = LOUPE_SIZE / sampleSpan;
  ctx.strokeStyle = "rgba(255, 255, 255, 0.14)";
  ctx.lineWidth = 1;
  for (let i = 1; i < sampleSpan; i += 1) {
    const pos = Math.round(i * cellSize) + 0.5;
    ctx.beginPath();
    ctx.moveTo(pos, 0);
    ctx.lineTo(pos, LOUPE_SIZE);
    ctx.moveTo(0, pos);
    ctx.lineTo(LOUPE_SIZE, pos);
    ctx.stroke();
  }

  const centerOffset = half * cellSize;
  ctx.strokeStyle = "#4c8dff";
  ctx.lineWidth = 2;
  ctx.strokeRect(centerOffset, centerOffset, cellSize, cellSize);
}

function isRectSelectionMode(mode: OverlayMode): boolean {
  return mode === "region" || mode === "record_region";
}

function isWindowSelectionMode(mode: OverlayMode): boolean {
  return mode === "window" || mode === "record_window";
}

function overlayHintText(mode: OverlayMode, t: UiMessages): string {
  switch (mode) {
    case "record_region":
      return t.overlay.hintRecordRegion;
    case "record_window":
      return t.overlay.hintRecordWindow;
    case "window":
      return t.overlay.hintWindow;
    default:
      return t.overlay.hintRegion;
  }
}

export default function CaptureOverlay({ monitorId }: CaptureOverlayProps) {
  const t = useWindowMessages();
  const [bootstrap, setBootstrap] = useState<OverlayBootstrap | null>(null);
  const [mode, setMode] = useState<OverlayMode>("region");
  const [includeShadow, setIncludeShadow] = useState(true);
  const [selection, setSelection] = useState<PixelRect | null>(null);
  const [cursor, setCursor] = useState<{ x: number; y: number; clientX: number; clientY: number } | null>(null);
  const [loupeZoom, setLoupeZoom] = useState(8);
  const [hoveredWindow, setHoveredWindow] = useState<WindowOverlayRect | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const bgCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const loupeCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const probeCtxRef = useRef<CanvasRenderingContext2D | null>(null);
  const dragRef = useRef<DragState | null>(null);
  const pendingMoveRef = useRef<{
    clientX: number;
    clientY: number;
    shiftKey: boolean;
  } | null>(null);
  const moveRafRef = useRef<number | null>(null);

  useEffect(() => {
    const probeCanvas = document.createElement("canvas");
    probeCanvas.width = 1;
    probeCanvas.height = 1;
    probeCtxRef.current = probeCanvas.getContext("2d", { willReadFrequently: true });
    return () => {
      probeCtxRef.current = null;
      if (moveRafRef.current !== null) {
        cancelAnimationFrame(moveRafRef.current);
        moveRafRef.current = null;
      }
    };
  }, []);

  useEffect(() => {
    let cancelled = false;
    async function load() {
      const [meta, pngBuffer] = await Promise.all([
        invoke<OverlayBootstrap>("get_overlay_bootstrap", { monitorId }),
        invoke<ArrayBuffer>("get_overlay_image", { monitorId }),
      ]);
      if (cancelled) return;

      setBootstrap(meta);
      setMode(meta.mode);
      setIncludeShadow(meta.includeWindowShadow);

      const blob = new Blob([pngBuffer], { type: "image/png" });
      const bitmap = await createImageBitmap(blob);
      if (cancelled) {
        bitmap.close();
        return;
      }

      const canvas = bgCanvasRef.current;
      if (canvas) {
        canvas.width = bitmap.width;
        canvas.height = bitmap.height;
        const ctx = canvas.getContext("2d");
        if (ctx) {
          ctx.drawImage(bitmap, 0, 0);
        }
      }
      bitmap.close();
    }

    load().catch(() => {
      void invoke("cancel_overlay_capture");
    });

    return () => {
      cancelled = true;
    };
  }, [monitorId]);

  const toPixelPoint = useCallback(
    (clientX: number, clientY: number) => {
      const maxW = bootstrap?.monitor.pixelWidth ?? window.innerWidth;
      const maxH = bootstrap?.monitor.pixelHeight ?? window.innerHeight;
      const scaleX = maxW / Math.max(1, window.innerWidth);
      const scaleY = maxH / Math.max(1, window.innerHeight);
      return {
        x: clamp(Math.round(clientX * scaleX), 0, maxW),
        y: clamp(Math.round(clientY * scaleY), 0, maxH),
      };
    },
    [bootstrap],
  );

  const toCssBox = useCallback(
    (rect: PixelRect) => {
      const maxW = bootstrap?.monitor.pixelWidth ?? window.innerWidth;
      const maxH = bootstrap?.monitor.pixelHeight ?? window.innerHeight;
      const scaleX = maxW / Math.max(1, window.innerWidth);
      const scaleY = maxH / Math.max(1, window.innerHeight);
      return {
        left: rect.x / scaleX,
        top: rect.y / scaleY,
        width: rect.width / scaleX,
        height: rect.height / scaleY,
      };
    },
    [bootstrap],
  );

  const commitRegion = useCallback(
    async (rect: PixelRect) => {
      if (busy || rect.width < 1 || rect.height < 1) return;
      setBusy(true);
      setNotice(null);
      const regionPayload = {
        monitorId,
        pixelX: rect.x,
        pixelY: rect.y,
        pixelWidth: rect.width,
        pixelHeight: rect.height,
      };
      try {
        if (mode === "record_region") {
          await invoke("start_recording", {
            target: {
              kind: "region",
              monitorId,
              pixelX: rect.x,
              pixelY: rect.y,
              pixelWidth: rect.width,
              pixelHeight: rect.height,
            },
          });
        } else {
          await invoke("commit_region_capture", { region: regionPayload });
        }
      } catch (err: unknown) {
        setNotice(err instanceof Error ? err.message : String(err));
      } finally {
        setBusy(false);
      }
    },
    [busy, mode, monitorId],
  );

  const commitWindow = useCallback(
    async (win: WindowOverlayRect) => {
      if (busy) return;
      setBusy(true);
      try {
        if (mode === "record_window") {
          await invoke("start_recording", {
            target: {
              kind: "window",
              windowId: win.id,
              title: win.title || win.appName || "Window",
            },
          });
        } else {
          await invoke("commit_window_capture", {
            monitorId,
            windowId: win.id,
            includeShadow,
          });
        }
      } catch (err: unknown) {
        setNotice(err instanceof Error ? err.message : String(err));
      } finally {
        setBusy(false);
      }
    },
    [busy, includeShadow, mode, monitorId],
  );

  useEffect(() => {
    if (!cursor || !loupeCanvasRef.current || !bgCanvasRef.current) return;
    if (bgCanvasRef.current.width === 0) return;
    renderLoupeCanvas(loupeCanvasRef.current, bgCanvasRef.current, cursor.x, cursor.y, loupeZoom);
  }, [cursor, loupeZoom, mode, bootstrap]);

  const keyStateRef = useRef({
    bootstrap,
    commitRegion,
    commitWindow,
    cursor,
    hoveredWindow,
    mode,
    selection,
  });
  keyStateRef.current = {
    bootstrap,
    commitRegion,
    commitWindow,
    cursor,
    hoveredWindow,
    mode,
    selection,
  };

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      const {
        bootstrap: curBootstrap,
        commitRegion: curCommitRegion,
        commitWindow: curCommitWindow,
        cursor: curCursor,
        hoveredWindow: curHoveredWindow,
        mode: curMode,
        selection: curSelection,
      } = keyStateRef.current;

      if (event.key === "Escape") {
        event.preventDefault();
        void invoke("cancel_overlay_capture");
        return;
      }
      if (event.key === " ") {
        event.preventDefault();
        setMode((prev) => (prev === "window" ? "region" : "window"));
        return;
      }
      if (event.key === "=" || event.key === "+") {
        event.preventDefault();
        setLoupeZoom((z) => clampLoupeZoom(z + 2));
        return;
      }
      if (event.key === "-") {
        event.preventDefault();
        setLoupeZoom((z) => clampLoupeZoom(z - 2));
        return;
      }
      if ((event.key === "c" || event.key === "C") && curCursor) {
        event.preventDefault();
        const color = samplePixelColor(bgCanvasRef.current, probeCtxRef.current, curCursor.x, curCursor.y);
        const text = event.shiftKey ? color.rgb : color.hex;
        void invoke("copy_text_to_clipboard", { text }).then(() => {
          void invoke("cancel_overlay_capture");
        });
        return;
      }
      if (event.key === "Enter") {
        event.preventDefault();
        if (isRectSelectionMode(curMode) && curSelection) {
          void curCommitRegion(curSelection);
        } else if (isWindowSelectionMode(curMode) && curHoveredWindow) {
          void curCommitWindow(curHoveredWindow);
        }
        return;
      }
      if ((event.key === "Backspace" || event.key === "Delete") && isRectSelectionMode(curMode)) {
        event.preventDefault();
        setSelection(null);
        return;
      }
      if (!curBootstrap || !isRectSelectionMode(curMode)) return;

      const delta = arrowDelta(event.key);
      if (!delta) return;
      event.preventDefault();

      const maxW = curBootstrap.monitor.pixelWidth;
      const maxH = curBootstrap.monitor.pixelHeight;
      if (curSelection) {
        setSelection((prev) => {
          if (!prev) return prev;
          return event.shiftKey
            ? resizeRectByDelta(prev, delta.dx, delta.dy, maxW, maxH)
            : nudgeRect(prev, delta.dx, delta.dy, maxW, maxH);
        });
      } else if (curCursor) {
        const nextX = clamp(curCursor.x + delta.dx, 0, maxW);
        const nextY = clamp(curCursor.y + delta.dy, 0, maxH);
        const scaleX = maxW / Math.max(1, window.innerWidth);
        const scaleY = maxH / Math.max(1, window.innerHeight);
        setCursor({
          x: nextX,
          y: nextY,
          clientX: nextX / scaleX,
          clientY: nextY / scaleY,
        });
      }
    }

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, []);

  const handleSurfacePointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0 || !bootstrap) return;
    const point = toPixelPoint(event.clientX, event.clientY);

    if (isWindowSelectionMode(mode)) {
      const target = hitTestWindow(bootstrap.windows, point.x, point.y);
      if (target) {
        void commitWindow(target);
      }
      return;
    }

    event.currentTarget.setPointerCapture(event.pointerId);
    dragRef.current = { kind: "create", startX: point.x, startY: point.y };
    setSelection({ x: point.x, y: point.y, width: 0, height: 0 });
    setNotice(null);
  };

  const applyPendingPointerMove = useCallback(() => {
    moveRafRef.current = null;
    const pending = pendingMoveRef.current;
    pendingMoveRef.current = null;
    if (!pending || !bootstrap) return;

    const point = toPixelPoint(pending.clientX, pending.clientY);
    setCursor({ x: point.x, y: point.y, clientX: pending.clientX, clientY: pending.clientY });

    if (isWindowSelectionMode(mode)) {
      setHoveredWindow(hitTestWindow(bootstrap.windows, point.x, point.y));
      return;
    }

    const drag = dragRef.current;
    if (!drag) return;

    const maxW = bootstrap.monitor.pixelWidth;
    const maxH = bootstrap.monitor.pixelHeight;
    setSelection(normalizeRect(drag.startX, drag.startY, point.x, point.y, pending.shiftKey, maxW, maxH));
  }, [bootstrap, mode, toPixelPoint]);

  const handlePointerMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (!bootstrap) return;
    pendingMoveRef.current = {
      clientX: event.clientX,
      clientY: event.clientY,
      shiftKey: event.shiftKey,
    };
    if (moveRafRef.current === null) {
      moveRafRef.current = requestAnimationFrame(applyPendingPointerMove);
    }
  };

  const handlePointerUp = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (moveRafRef.current !== null) {
      cancelAnimationFrame(moveRafRef.current);
      moveRafRef.current = null;
    }
    pendingMoveRef.current = null;

    const drag = dragRef.current;
    dragRef.current = null;
    if (drag?.kind !== "create" || !bootstrap) return;

    const point = toPixelPoint(event.clientX, event.clientY);
    const finalRect = normalizeRect(
      drag.startX,
      drag.startY,
      point.x,
      point.y,
      event.shiftKey,
      bootstrap.monitor.pixelWidth,
      bootstrap.monitor.pixelHeight,
    );
    if (finalRect.width < 2 || finalRect.height < 2) {
      setSelection(null);
      return;
    }
    setSelection(finalRect);
    void commitRegion(finalRect);
  };

  const handlePointerCancel = () => {
    if (moveRafRef.current !== null) {
      cancelAnimationFrame(moveRafRef.current);
      moveRafRef.current = null;
    }
    pendingMoveRef.current = null;
    if (dragRef.current?.kind !== "create") return;
    dragRef.current = null;
    setSelection(null);
  };

  const rectMode = isRectSelectionMode(mode);
  const windowMode = isWindowSelectionMode(mode);
  const showToolbar = shouldShowOverlayToolbar(mode, selection);
  const activeBox =
    rectMode && selection && selection.width > 0 && selection.height > 0
      ? toCssBox(selection)
      : windowMode && hoveredWindow
        ? toCssBox({
            x: hoveredWindow.pixelX,
            y: hoveredWindow.pixelY,
            width: hoveredWindow.pixelWidth,
            height: hoveredWindow.pixelHeight,
          })
        : null;

  const currentHex = cursor
    ? samplePixelColor(bgCanvasRef.current, probeCtxRef.current, cursor.x, cursor.y).hex
    : "#000000";
  const loupePos = computeLoupePosition(cursor?.clientX ?? 0, cursor?.clientY ?? 0);

  return (
    <div
      className="overlay-root"
      onPointerDown={handleSurfacePointerDown}
      onPointerMove={handlePointerMove}
      onPointerUp={handlePointerUp}
      onPointerCancel={handlePointerCancel}
      onWheel={(event) => {
        const step = event.deltaY < 0 ? 2 : -2;
        setLoupeZoom((z) => clampLoupeZoom(z + step));
      }}
    >
      <canvas ref={bgCanvasRef} className="overlay-bg-canvas" />
      {!activeBox && <div className="overlay-dim" />}

      {showToolbar && (
        <div className="overlay-toolbar" onPointerDown={(event) => event.stopPropagation()}>
          <button type="button" className={mode === "region" ? "chip-btn active" : "chip-btn"} onClick={() => setMode("region")}>
            <RegionIcon size={13} />
            <span>{t.overlay.region}</span>
          </button>
          <button type="button" className={mode === "window" ? "chip-btn active" : "chip-btn"} onClick={() => setMode("window")}>
            <WindowCaptureIcon size={13} />
            <span>{t.overlay.window}</span>
          </button>
          <button
            type="button"
            className={mode === "record_region" ? "chip-btn active" : "chip-btn"}
            onClick={() => setMode("record_region")}
          >
            <RecordDotIcon size={13} className="rec-accent" />
            <span>{t.overlay.recordRegion}</span>
          </button>
          <button
            type="button"
            className={mode === "record_window" ? "chip-btn active" : "chip-btn"}
            onClick={() => setMode("record_window")}
          >
            <RecordDotIcon size={13} className="rec-accent" />
            <span>{t.overlay.recordWindow}</span>
          </button>
          {mode === "window" && (
            <label className="overlay-check">
              <input
                type="checkbox"
                checked={includeShadow}
                onChange={(event) => setIncludeShadow(event.target.checked)}
              />
              {t.overlay.shadow}
            </label>
          )}
          <span className="toolbar-divider" />
          <span className="overlay-hint">{overlayHintText(mode, t)}</span>
          <button
            type="button"
            className="icon-btn"
            title={t.overlay.cancelTitle}
            aria-label={t.overlay.cancel}
            onClick={() => void invoke("cancel_overlay_capture")}
          >
            <CloseIcon size={13} />
          </button>
        </div>
      )}

      {notice && (
        <div className="overlay-notice" onPointerDown={(event) => event.stopPropagation()}>
          {notice}
        </div>
      )}

      {activeBox && (
        <div
          className={rectMode ? "selection-box" : "window-highlight-box"}
          style={{
            left: `${activeBox.left}px`,
            top: `${activeBox.top}px`,
            width: `${activeBox.width}px`,
            height: `${activeBox.height}px`,
          }}
        >
          <div
            className="selection-size-badge"
            style={activeBox.top < 46 ? { top: "8px", left: "8px" } : undefined}
          >
            {rectMode && selection
              ? `${selection.width} × ${selection.height}`
              : hoveredWindow
                ? `${hoveredWindow.appName || hoveredWindow.title} (${hoveredWindow.pixelWidth} × ${hoveredWindow.pixelHeight})`
                : ""}
          </div>
        </div>
      )}

      {rectMode && cursor && (
        <div
          className="loupe-panel"
          style={{ left: `${loupePos.left}px`, top: `${loupePos.top}px` }}
        >
          <canvas ref={loupeCanvasRef} width={LOUPE_SIZE} height={LOUPE_SIZE} />
          <div className="loupe-meta">
            <span>
              {cursor.x}, {cursor.y}
            </span>
            <span className="loupe-color">
              <i style={{ backgroundColor: currentHex }} />
              {currentHex}
            </span>
            <span>{loupeZoom}x</span>
          </div>
        </div>
      )}
    </div>
  );
}

function arrowDelta(key: string): { dx: number; dy: number } | null {
  switch (key) {
    case "ArrowLeft":
      return { dx: -1, dy: 0 };
    case "ArrowRight":
      return { dx: 1, dy: 0 };
    case "ArrowUp":
      return { dx: 0, dy: -1 };
    case "ArrowDown":
      return { dx: 0, dy: 1 };
    default:
      return null;
  }
}

function computeLoupePosition(clientX: number, clientY: number): { left: number; top: number } {
  const panelWidth = LOUPE_SIZE + 12;
  const panelHeight = LOUPE_SIZE + 40;
  const offset = 22;
  const preferRight = clientX + offset + panelWidth < window.innerWidth;
  const preferBottom = clientY + offset + panelHeight < window.innerHeight;
  return {
    left: preferRight ? clientX + offset : Math.max(8, clientX - offset - panelWidth),
    top: preferBottom ? clientY + offset : Math.max(8, clientY - offset - panelHeight),
  };
}
