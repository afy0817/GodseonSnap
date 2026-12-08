import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { startDrag } from "@crabnebula/tauri-plugin-drag";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  getAnnotationBounds,
  hitTestAnnotation,
  moveAnnotation,
  nextCounterNumber,
  resizeAnnotation,
  rgbToRgbString,
} from "../editor/geometry";
import {
  canvasToPngBytes,
  cropCanvas,
  expandCanvas,
  renderComposedCanvas,
  renderEditorView,
  resizeCanvas,
  rotateCanvas90,
} from "../editor/render";
import {
  DEFAULT_TOOL_STYLE,
  KOREAN_FONT_STACK,
  type Annotation,
  type RectBounds,
  type ToolStyle,
  type ToolType,
} from "../editor/types";
import { clamp, normalizeRect, rgbToHex, type ResizeHandle } from "../overlayMath";
import { invokeBinary } from "../ipcBinary";
import type { UiMessages } from "../i18n";
import type { CaptureMetadata, OcrOutputResult, PreparedDragFiles, QrMatch, Settings } from "../types";
import EditorToolbar from "./EditorToolbar";
import { CopyIcon, QrCodeIcon, ScanTextIcon } from "./Icons";
import { ExpandPopover, ResizePopover } from "./TransformPopover";

interface EditorCanvasProps {
  t: UiMessages;
  os?: string;
  captureMeta: CaptureMetadata;
  imageBuffer: ArrayBuffer;
  settings: Settings | null;
  onNotify: (message: string) => void;
  onError: (message: string) => void;
}

interface EditorSnapshot {
  baseCanvas: HTMLCanvasElement;
  annotations: Annotation[];
}

type InteractionState =
  | { kind: "draw"; startX: number; startY: number; draft: Annotation }
  | { kind: "move"; id: string; origin: Annotation; startX: number; startY: number; changed: boolean }
  | { kind: "resize"; id: string; origin: Annotation; handle: ResizeHandle; changed: boolean }
  | { kind: "crop"; startX: number; startY: number }
  | { kind: "ocrRegion"; startX: number; startY: number; rect: RectBounds };

interface TextDraft {
  id: string | null;
  x: number;
  y: number;
  value: string;
}

const RESIZE_HANDLES: ResizeHandle[] = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];
const EYEDROPPER_LOUPE_SIZE = 104;

function createId(): string {
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`;
}

function createDraftForTool(
  tool: ToolType,
  x: number,
  y: number,
  style: ToolStyle,
): Annotation | null {
  const id = createId();
  switch (tool) {
    case "arrow":
      return { id, kind: "arrow", x1: x, y1: y, x2: x, y2: y, color: style.color, strokeWidth: style.strokeWidth };
    case "line":
      return { id, kind: "line", x1: x, y1: y, x2: x, y2: y, color: style.color, strokeWidth: style.strokeWidth };
    case "rect":
      return { id, kind: "rect", x, y, width: 0, height: 0, color: style.color, strokeWidth: style.strokeWidth };
    case "ellipse":
      return { id, kind: "ellipse", x, y, width: 0, height: 0, color: style.color, strokeWidth: style.strokeWidth };
    case "pen":
      return { id, kind: "pen", points: [{ x, y }], color: style.color, strokeWidth: style.strokeWidth };
    case "highlighter":
      return { id, kind: "highlighter", points: [{ x, y }], color: style.color, strokeWidth: style.strokeWidth };
    case "mosaic":
      return { id, kind: "mosaic", x, y, width: 0, height: 0, blockSize: style.mosaicBlockSize };
    case "blur":
      return { id, kind: "blur", x, y, width: 0, height: 0, radius: style.blurRadius };
    default:
      return null;
  }
}

function updateDraftWithPoint(
  draft: Annotation,
  startX: number,
  startY: number,
  x: number,
  y: number,
  shiftKey: boolean,
  maxW: number,
  maxH: number,
): Annotation {
  switch (draft.kind) {
    case "arrow":
    case "line": {
      let x2 = x;
      let y2 = y;
      if (shiftKey) {
        if (Math.abs(x - startX) >= Math.abs(y - startY)) {
          y2 = startY;
        } else {
          x2 = startX;
        }
      }
      return { ...draft, x2, y2 };
    }
    case "rect":
    case "ellipse":
    case "mosaic":
    case "blur": {
      const rect = normalizeRect(startX, startY, x, y, shiftKey, maxW, maxH);
      return { ...draft, x: rect.x, y: rect.y, width: rect.width, height: rect.height };
    }
    case "pen":
    case "highlighter":
      return { ...draft, points: [...draft.points, { x, y }] };
    default:
      return draft;
  }
}

function isMeaningfulAnnotation(ann: Annotation): boolean {
  switch (ann.kind) {
    case "arrow":
    case "line":
      return Math.hypot(ann.x2 - ann.x1, ann.y2 - ann.y1) >= 4;
    case "rect":
    case "ellipse":
    case "mosaic":
    case "blur":
      return ann.width >= 4 && ann.height >= 4;
    case "pen":
    case "highlighter":
      return ann.points.length >= 2;
    case "text":
      return ann.text.trim().length > 0;
    case "counter":
      return true;
  }
}

function applyStylePatchToAnnotation(ann: Annotation, patch: Partial<ToolStyle>): Annotation {
  switch (ann.kind) {
    case "arrow":
    case "line":
    case "rect":
    case "ellipse":
    case "pen":
    case "highlighter":
      return {
        ...ann,
        color: patch.color ?? ann.color,
        strokeWidth: patch.strokeWidth ?? ann.strokeWidth,
      };
    case "counter":
      return { ...ann, color: patch.color ?? ann.color };
    case "text":
      return {
        ...ann,
        color: patch.color ?? ann.color,
        fontSize: patch.fontSize ?? ann.fontSize,
        strokeColor: patch.textStrokeColor ?? ann.strokeColor,
        strokeWidth: patch.textStrokeWidth ?? ann.strokeWidth,
        backgroundColor: patch.textBgColor ?? ann.backgroundColor,
      };
    case "mosaic":
      return { ...ann, blockSize: patch.mosaicBlockSize ?? ann.blockSize };
    case "blur":
      return { ...ann, radius: patch.blurRadius ?? ann.radius };
  }
}

function syncStyleFromAnnotation(ann: Annotation, current: ToolStyle): ToolStyle {
  switch (ann.kind) {
    case "arrow":
    case "line":
    case "rect":
    case "ellipse":
    case "pen":
    case "highlighter":
      return { ...current, color: ann.color, strokeWidth: ann.strokeWidth };
    case "counter":
      return { ...current, color: ann.color };
    case "text":
      return {
        ...current,
        color: ann.color,
        fontSize: ann.fontSize,
        textStrokeColor: ann.strokeColor,
        textStrokeWidth: ann.strokeWidth,
        textBgColor: ann.backgroundColor,
      };
    case "mosaic":
      return { ...current, mosaicBlockSize: ann.blockSize };
    case "blur":
      return { ...current, blurRadius: ann.radius };
  }
}

export default function EditorCanvas({
  t,
  os,
  captureMeta,
  imageBuffer,
  settings,
  onNotify,
  onError,
}: EditorCanvasProps) {
  const [history, setHistory] = useState<EditorSnapshot[]>([]);
  const [historyIndex, setHistoryIndex] = useState(-1);
  const [tool, setTool] = useState<ToolType>("arrow");
  const [style, setStyle] = useState<ToolStyle>(DEFAULT_TOOL_STYLE);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [draftAnnotation, setDraftAnnotation] = useState<Annotation | null>(null);
  const [cropRect, setCropRect] = useState<RectBounds | null>(null);
  const [textDraft, setTextDraft] = useState<TextDraft | null>(null);
  const [transformModal, setTransformModal] = useState<"resize" | "expand" | null>(null);
  const [eyedropperFormat, setEyedropperFormat] = useState<"hex" | "rgb">("hex");
  const [pickedColor, setPickedColor] = useState<{ hex: string; rgb: string } | null>(null);
  const [eyedropperCursor, setEyedropperCursor] = useState<{
    x: number;
    y: number;
    clientX: number;
    clientY: number;
    hex: string;
    rgb: string;
  } | null>(null);
  const [busy, setBusy] = useState(false);
  const [detectedQrs, setDetectedQrs] = useState<QrMatch[]>([]);
  const [activeQrIndex, setActiveQrIndex] = useState<number | null>(null);
  const [showQrMarkers, setShowQrMarkers] = useState(true);
  const [ocrResult, setOcrResult] = useState<OcrOutputResult | null>(null);
  const [ocrTextDraft, setOcrTextDraft] = useState("");
  const [viewportSize, setViewportSize] = useState<{ width: number; height: number }>({
    width: 0,
    height: 0,
  });

  const viewportRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const eyedropperLoupeRef = useRef<HTMLCanvasElement | null>(null);
  const brushGuideRef = useRef<HTMLDivElement | null>(null);
  const interactionRef = useRef<InteractionState | null>(null);
  const qrCardRefs = useRef<(HTMLDivElement | null)[]>([]);
  const onErrorRef = useRef(onError);
  onErrorRef.current = onError;

  const currentSnapshot = historyIndex >= 0 ? history[historyIndex] ?? null : null;
  const isBrushTool = tool === "pen" || tool === "highlighter";

  const computeBrushDisplayDiameter = useCallback(() => {
    const canvas = canvasRef.current;
    const rawDiameter = tool === "highlighter" ? Math.max(14, style.strokeWidth * 3) : style.strokeWidth;
    if (!canvas || canvas.width <= 0) {
      return Math.max(4, rawDiameter);
    }
    const rect = canvas.getBoundingClientRect();
    const scale = rect.width / canvas.width;
    return Math.max(4, rawDiameter * scale);
  }, [style.strokeWidth, tool]);

  const updateBrushGuide = useCallback(
    (clientX: number, clientY: number) => {
      const el = brushGuideRef.current;
      if (!el || !isBrushTool) return;
      const diameter = computeBrushDisplayDiameter();
      el.style.left = `${clientX}px`;
      el.style.top = `${clientY}px`;
      el.style.width = `${diameter}px`;
      el.style.height = `${diameter}px`;
      el.style.display = "block";
    },
    [computeBrushDisplayDiameter, isBrushTool],
  );

  const hideBrushGuide = useCallback(() => {
    const el = brushGuideRef.current;
    if (el) {
      el.style.display = "none";
    }
  }, []);

  useEffect(() => {
    const el = brushGuideRef.current;
    if (!el) return;
    if (!isBrushTool) {
      el.style.display = "none";
      return;
    }
    if (el.style.display === "block") {
      const diameter = computeBrushDisplayDiameter();
      el.style.width = `${diameter}px`;
      el.style.height = `${diameter}px`;
    }
  }, [computeBrushDisplayDiameter, isBrushTool, viewportSize, currentSnapshot]);

  useEffect(() => {
    const el = viewportRef.current;
    if (!el) return;
    const update = () => {
      setViewportSize({
        width: Math.max(0, el.clientWidth - 36),
        height: Math.max(0, el.clientHeight - 36),
      });
    };
    update();
    const observer = new ResizeObserver(update);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const canvasDisplayStyle = useMemo(() => {
    if (!currentSnapshot || viewportSize.width <= 0 || viewportSize.height <= 0) {
      return undefined;
    }
    const baseW = Math.max(1, currentSnapshot.baseCanvas.width);
    const baseH = Math.max(1, currentSnapshot.baseCanvas.height);
    const scale = Math.min(viewportSize.width / baseW, viewportSize.height / baseH, 1);
    return {
      width: `${Math.max(1, Math.round(baseW * scale))}px`,
      height: `${Math.max(1, Math.round(baseH * scale))}px`,
    };
  }, [currentSnapshot, viewportSize]);

  useEffect(() => {
    let cancelled = false;
    async function loadBitmap() {
      const blob = new Blob([imageBuffer], { type: "image/png" });
      const bitmap = await createImageBitmap(blob);
      if (cancelled) {
        bitmap.close();
        return;
      }
      const baseCanvas = document.createElement("canvas");
      baseCanvas.width = bitmap.width;
      baseCanvas.height = bitmap.height;
      const ctx = baseCanvas.getContext("2d");
      if (ctx) {
        ctx.drawImage(bitmap, 0, 0);
      }
      bitmap.close();
      const longest = Math.max(baseCanvas.width, baseCanvas.height);
      const autoStroke = longest >= 1800 ? 8 : DEFAULT_TOOL_STYLE.strokeWidth;
      const autoFont = longest >= 1800 ? 36 : DEFAULT_TOOL_STYLE.fontSize;
      setStyle((prev) => ({
        ...prev,
        strokeWidth: autoStroke,
        fontSize: autoFont,
      }));
      setHistory([{ baseCanvas, annotations: [] }]);
      setHistoryIndex(0);
      setSelectedId(null);
      setDraftAnnotation(null);
      setCropRect(null);
      setTextDraft(null);
      setTransformModal(null);
      setOcrResult(null);
      setOcrTextDraft("");
      setDetectedQrs([]);
      setActiveQrIndex(null);

      invoke<QrMatch[]>("detect_latest_capture_qr", { captureId: captureMeta.id })
        .then((matches) => {
          if (!cancelled) {
            setDetectedQrs(matches);
          }
        })
        .catch(() => {
          // Automatic QR scan is best-effort and should not block editing.
        });
    }

    loadBitmap().catch((err: unknown) => {
      onErrorRef.current(err instanceof Error ? err.message : String(err));
    });
    return () => {
      cancelled = true;
    };
  }, [captureMeta.id, imageBuffer]);

  const pushSnapshot = useCallback(
    (next: EditorSnapshot) => {
      setHistory((prev) => {
        const sliced = prev.slice(0, historyIndex + 1);
        return [...sliced, next];
      });
      setHistoryIndex((idx) => idx + 1);
    },
    [historyIndex],
  );

  const replaceCurrentAnnotations = useCallback(
    (updater: (annotations: Annotation[]) => Annotation[]) => {
      setHistory((prev) =>
        prev.map((snap, idx) =>
          idx === historyIndex ? { ...snap, annotations: updater(snap.annotations) } : snap,
        ),
      );
    },
    [historyIndex],
  );

  useEffect(() => {
    if (!currentSnapshot || !canvasRef.current) return;
    const canvas = canvasRef.current;
    if (canvas.width !== currentSnapshot.baseCanvas.width || canvas.height !== currentSnapshot.baseCanvas.height) {
      canvas.width = currentSnapshot.baseCanvas.width;
      canvas.height = currentSnapshot.baseCanvas.height;
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    renderEditorView(
      ctx,
      currentSnapshot.baseCanvas,
      currentSnapshot.annotations,
      draftAnnotation,
      selectedId,
      cropRect,
    );
  }, [currentSnapshot, draftAnnotation, selectedId, cropRect]);

  useEffect(() => {
    if (tool !== "eyedropper" || !eyedropperCursor || !eyedropperLoupeRef.current || !canvasRef.current) {
      return;
    }
    const loupe = eyedropperLoupeRef.current;
    const ctx = loupe.getContext("2d");
    if (!ctx) return;
    const zoom = 8;
    const span = Math.floor(EYEDROPPER_LOUPE_SIZE / zoom);
    const half = Math.floor(span / 2);
    ctx.imageSmoothingEnabled = false;
    ctx.fillStyle = "#111317";
    ctx.fillRect(0, 0, EYEDROPPER_LOUPE_SIZE, EYEDROPPER_LOUPE_SIZE);
    ctx.drawImage(
      canvasRef.current,
      Math.floor(eyedropperCursor.x) - half,
      Math.floor(eyedropperCursor.y) - half,
      span,
      span,
      0,
      0,
      EYEDROPPER_LOUPE_SIZE,
      EYEDROPPER_LOUPE_SIZE,
    );
    const cell = EYEDROPPER_LOUPE_SIZE / span;
    ctx.strokeStyle = "#4c8dff";
    ctx.lineWidth = 2;
    ctx.strokeRect(half * cell, half * cell, cell, cell);
  }, [eyedropperCursor, tool]);

  const selectedAnnotation = useMemo(() => {
    if (!currentSnapshot || !selectedId) return null;
    return currentSnapshot.annotations.find((item) => item.id === selectedId) ?? null;
  }, [currentSnapshot, selectedId]);

  const toCanvasPoint = useCallback((clientX: number, clientY: number) => {
    const canvas = canvasRef.current;
    if (!canvas) return { x: 0, y: 0 };
    const rect = canvas.getBoundingClientRect();
    const scaleX = canvas.width / Math.max(1, rect.width);
    const scaleY = canvas.height / Math.max(1, rect.height);
    return {
      x: clamp(Math.round((clientX - rect.left) * scaleX), 0, canvas.width),
      y: clamp(Math.round((clientY - rect.top) * scaleY), 0, canvas.height),
    };
  }, []);

  const exportFinalPng = useCallback(async (): Promise<{ bytes: Uint8Array; width: number; height: number }> => {
    if (!currentSnapshot) {
      throw new Error("No image loaded in editor");
    }
    const composed = renderComposedCanvas(currentSnapshot.baseCanvas, currentSnapshot.annotations);
    const pngBytes = await canvasToPngBytes(composed);
    return {
      bytes: pngBytes,
      width: composed.width,
      height: composed.height,
    };
  }, [currentSnapshot]);

  const handleCopyImage = useCallback(async () => {
    if (busy || !currentSnapshot) return;
    setBusy(true);
    try {
      const { bytes } = await exportFinalPng();
      await invokeBinary("copy_png_to_clipboard", bytes);
      onNotify(t.editor.copiedClipboard);
    } catch (err: unknown) {
      onError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }, [busy, currentSnapshot, exportFinalPng, onError, onNotify, t]);

  const handleQuickSave = useCallback(async () => {
    if (busy || !currentSnapshot) return;
    setBusy(true);
    try {
      const { bytes } = await exportFinalPng();
      const savedPath = await invokeBinary<string>("quick_save_png", bytes, {
        sourceName: captureMeta.sourceName,
      });
      onNotify(t.editor.savedPath(savedPath));
    } catch (err: unknown) {
      onError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }, [busy, captureMeta.sourceName, currentSnapshot, exportFinalPng, onError, onNotify, t]);

  const handleSaveAs = useCallback(async () => {
    if (busy || !currentSnapshot) return;
    const defaultExt = settings?.defaultSaveFormat === "jpeg" ? "jpg" : settings?.defaultSaveFormat ?? "png";
    const filePath = await save({
      defaultPath: `GodseonSnap-${captureMeta.id}.${defaultExt}`,
      filters: [
        { name: "PNG Image", extensions: ["png"] },
        { name: "JPEG Image", extensions: ["jpg", "jpeg"] },
        { name: "WebP Image", extensions: ["webp"] },
      ],
    });
    if (!filePath) return;

    setBusy(true);
    try {
      const { bytes } = await exportFinalPng();
      await invokeBinary<string>("save_png_as", bytes, { path: filePath });
      onNotify(t.editor.savedPath(filePath));
    } catch (err: unknown) {
      onError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }, [busy, captureMeta.id, currentSnapshot, exportFinalPng, onError, onNotify, settings?.defaultSaveFormat, t]);

  const handlePinImage = useCallback(async () => {
    if (busy || !currentSnapshot) return;
    setBusy(true);
    try {
      const { bytes, width, height } = await exportFinalPng();
      await invokeBinary("create_pin_window", bytes, {
        width,
        height,
        title: `Pin · ${captureMeta.sourceName}`,
      });
      onNotify(t.editor.pinned);
    } catch (err: unknown) {
      onError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }, [busy, captureMeta.sourceName, currentSnapshot, exportFinalPng, onError, onNotify, t]);

  const runOcrOnCanvas = useCallback(
    async (canvas: HTMLCanvasElement) => {
      if (busy) return;
      setBusy(true);
      onNotify(t.editor.ocrRunning);
      try {
        const pngBytes = await canvasToPngBytes(canvas);
        const result = await invokeBinary<OcrOutputResult>("recognize_png_ocr", pngBytes);
        setOcrResult(result);
        setOcrTextDraft(result.text);
        if (result.text.length > 0) {
          onNotify(t.editor.ocrDone(result.lines.length));
        } else {
          onNotify(t.editor.ocrEmpty);
        }
      } catch (err: unknown) {
        onError(err instanceof Error ? err.message : String(err));
      } finally {
        setBusy(false);
      }
    },
    [busy, onError, onNotify, t],
  );

  const handleRunFullOcr = useCallback(() => {
    if (!currentSnapshot) return;
    const composed = renderComposedCanvas(currentSnapshot.baseCanvas, currentSnapshot.annotations);
    void runOcrOnCanvas(composed);
  }, [currentSnapshot, runOcrOnCanvas]);

  const handleRunQrScan = useCallback(async () => {
    if (busy || !currentSnapshot) return;
    setBusy(true);
    try {
      const composed = renderComposedCanvas(currentSnapshot.baseCanvas, currentSnapshot.annotations);
      const pngBytes = await canvasToPngBytes(composed);
      const matches = await invokeBinary<QrMatch[]>("detect_png_qr", pngBytes);
      setDetectedQrs(matches);
      setActiveQrIndex(null);
      if (matches.length > 0) {
        onNotify(t.editor.qrFound(matches.length));
      } else {
        onNotify(t.editor.qrNotFound);
      }
    } catch (err: unknown) {
      onError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }, [busy, currentSnapshot, onError, onNotify, t]);

  const handleStartDragExport = useCallback(async () => {
    if (busy || !currentSnapshot) return;
    setBusy(true);
    try {
      const { bytes } = await exportFinalPng();
      const prepared = await invokeBinary<PreparedDragFiles>("prepare_drag_file", bytes, {
        sourceName: captureMeta.sourceName,
      });
      await startDrag({ item: [prepared.filePath], icon: prepared.iconPath });
    } catch (err: unknown) {
      onError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }, [busy, captureMeta.sourceName, currentSnapshot, exportFinalPng, onError]);

  const handleUndo = useCallback(() => {
    if (historyIndex <= 0) return;
    setHistoryIndex((idx) => idx - 1);
    setSelectedId(null);
    setCropRect(null);
    setTextDraft(null);
  }, [historyIndex]);

  const handleRedo = useCallback(() => {
    if (historyIndex >= history.length - 1) return;
    setHistoryIndex((idx) => idx + 1);
    setSelectedId(null);
    setCropRect(null);
    setTextDraft(null);
  }, [history.length, historyIndex]);

  const handleDeleteSelected = useCallback(() => {
    if (!currentSnapshot || !selectedId) return;
    pushSnapshot({
      baseCanvas: currentSnapshot.baseCanvas,
      annotations: currentSnapshot.annotations.filter((item) => item.id !== selectedId),
    });
    setSelectedId(null);
  }, [currentSnapshot, pushSnapshot, selectedId]);

  const commitBakedTransform = useCallback(
    (transformer: (composed: HTMLCanvasElement) => HTMLCanvasElement) => {
      if (!currentSnapshot) return;
      const composed = renderComposedCanvas(currentSnapshot.baseCanvas, currentSnapshot.annotations);
      const nextCanvas = transformer(composed);
      pushSnapshot({ baseCanvas: nextCanvas, annotations: [] });
      setSelectedId(null);
      setCropRect(null);
      setTransformModal(null);
      setDetectedQrs([]);
      setActiveQrIndex(null);
    },
    [currentSnapshot, pushSnapshot],
  );

  const handleApplyCrop = useCallback(() => {
    if (!cropRect || cropRect.width < 2 || cropRect.height < 2) return;
    commitBakedTransform((composed) => cropCanvas(composed, cropRect));
    setTool("select");
  }, [commitBakedTransform, cropRect]);

  const handleCommitTextDraft = useCallback(() => {
    if (!textDraft || !currentSnapshot) {
      setTextDraft(null);
      return;
    }
    const trimmed = textDraft.value.trim();
    if (!trimmed) {
      setTextDraft(null);
      return;
    }

    if (textDraft.id) {
      const next = currentSnapshot.annotations.map((ann) =>
        ann.id === textDraft.id && ann.kind === "text" ? { ...ann, text: trimmed } : ann,
      );
      pushSnapshot({ baseCanvas: currentSnapshot.baseCanvas, annotations: next });
      setSelectedId(textDraft.id);
    } else {
      const id = createId();
      const created: Annotation = {
        id,
        kind: "text",
        x: textDraft.x,
        y: textDraft.y,
        text: trimmed,
        color: style.color,
        fontSize: style.fontSize,
        strokeColor: style.textStrokeColor,
        strokeWidth: style.textStrokeWidth,
        backgroundColor: style.textBgColor,
      };
      pushSnapshot({
        baseCanvas: currentSnapshot.baseCanvas,
        annotations: [...currentSnapshot.annotations, created],
      });
      setSelectedId(id);
    }
    setTextDraft(null);
  }, [currentSnapshot, pushSnapshot, style, textDraft]);

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      if (textDraft) {
        if (event.key === "Escape") {
          event.preventDefault();
          setTextDraft(null);
        }
        return;
      }
      const target = event.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT")) {
        return;
      }
      const mod = event.metaKey || event.ctrlKey;
      if (mod && event.key.toLowerCase() === "z") {
        event.preventDefault();
        if (event.shiftKey) handleRedo();
        else handleUndo();
        return;
      }
      if (mod && event.key.toLowerCase() === "y") {
        event.preventDefault();
        handleRedo();
        return;
      }
      if (mod && event.key.toLowerCase() === "c") {
        event.preventDefault();
        void handleCopyImage();
        return;
      }
      if (mod && event.key.toLowerCase() === "s") {
        event.preventDefault();
        void handleQuickSave();
        return;
      }
      if ((event.key === "Delete" || event.key === "Backspace") && selectedId) {
        event.preventDefault();
        handleDeleteSelected();
        return;
      }
      if (event.key === "Enter" && tool === "crop" && cropRect) {
        event.preventDefault();
        handleApplyCrop();
      }
    }

    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [
    cropRect,
    handleApplyCrop,
    handleCopyImage,
    handleDeleteSelected,
    handleQuickSave,
    handleRedo,
    handleUndo,
    selectedId,
    textDraft,
    tool,
  ]);

  const handleUpdateStyle = (patch: Partial<ToolStyle>) => {
    setStyle((prev) => ({ ...prev, ...patch }));
    if (!currentSnapshot || !selectedId) return;
    const nextAnnotations = currentSnapshot.annotations.map((ann) =>
      ann.id === selectedId ? applyStylePatchToAnnotation(ann, patch) : ann,
    );
    pushSnapshot({ baseCanvas: currentSnapshot.baseCanvas, annotations: nextAnnotations });
  };

  const sampleCanvasPixel = (x: number, y: number) => {
    const canvas = canvasRef.current;
    if (!canvas) return null;
    const ctx = canvas.getContext("2d");
    if (!ctx) return null;
    const px = clamp(Math.floor(x), 0, canvas.width - 1);
    const py = clamp(Math.floor(y), 0, canvas.height - 1);
    const pixel = ctx.getImageData(px, py, 1, 1).data;
    return {
      hex: rgbToHex(pixel[0], pixel[1], pixel[2]),
      rgb: rgbToRgbString(pixel[0], pixel[1], pixel[2]),
    };
  };

  const handleCopyColorValue = useCallback(
    async (value: string) => {
      try {
        await invoke("copy_text_to_clipboard", { text: value });
        onNotify(t.editor.colorCopied(value));
      } catch (err: unknown) {
        onError(err instanceof Error ? err.message : String(err));
      }
    },
    [onError, onNotify, t],
  );

  const handleCanvasPointerDown = (event: ReactPointerEvent<HTMLCanvasElement>) => {
    if (event.button !== 0 || !currentSnapshot) return;
    if (textDraft) {
      handleCommitTextDraft();
      return;
    }

    const pt = toCanvasPoint(event.clientX, event.clientY);

    if (tool === "eyedropper") {
      const sampled = sampleCanvasPixel(pt.x, pt.y);
      if (sampled) {
        setPickedColor(sampled);
        void handleCopyColorValue(eyedropperFormat === "hex" ? sampled.hex : sampled.rgb);
      }
      return;
    }

    if (tool === "counter") {
      const id = createId();
      const created: Annotation = {
        id,
        kind: "counter",
        x: pt.x,
        y: pt.y,
        number: nextCounterNumber(currentSnapshot.annotations),
        color: style.color,
        radius: 18,
      };
      pushSnapshot({
        baseCanvas: currentSnapshot.baseCanvas,
        annotations: [...currentSnapshot.annotations, created],
      });
      setSelectedId(id);
      return;
    }

    if (tool === "text") {
      setTextDraft({ id: null, x: pt.x, y: pt.y, value: "" });
      return;
    }

    if (tool === "crop") {
      event.currentTarget.setPointerCapture(event.pointerId);
      interactionRef.current = { kind: "crop", startX: pt.x, startY: pt.y };
      setCropRect({ x: pt.x, y: pt.y, width: 0, height: 0 });
      return;
    }

    if (tool === "ocrRegion") {
      event.currentTarget.setPointerCapture(event.pointerId);
      const initialRect = { x: pt.x, y: pt.y, width: 0, height: 0 };
      interactionRef.current = { kind: "ocrRegion", startX: pt.x, startY: pt.y, rect: initialRect };
      setCropRect(initialRect);
      return;
    }

    if (tool === "select") {
      const hit = hitTestAnnotation(currentSnapshot.annotations, pt.x, pt.y);
      if (!hit) {
        setSelectedId(null);
        return;
      }
      setSelectedId(hit.id);
      setStyle((prev) => syncStyleFromAnnotation(hit, prev));
      event.currentTarget.setPointerCapture(event.pointerId);
      interactionRef.current = {
        kind: "move",
        id: hit.id,
        origin: hit,
        startX: pt.x,
        startY: pt.y,
        changed: false,
      };
      return;
    }

    const draft = createDraftForTool(tool, pt.x, pt.y, style);
    if (!draft) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    interactionRef.current = { kind: "draw", startX: pt.x, startY: pt.y, draft };
    setSelectedId(null);
    setDraftAnnotation(draft);
  };

  const handleCanvasPointerMove = (event: ReactPointerEvent<HTMLCanvasElement>) => {
    if (!currentSnapshot) return;
    if (isBrushTool) {
      updateBrushGuide(event.clientX, event.clientY);
    }
    const pt = toCanvasPoint(event.clientX, event.clientY);

    if (tool === "eyedropper") {
      const sampled = sampleCanvasPixel(pt.x, pt.y);
      if (sampled) {
        setEyedropperCursor({
          x: pt.x,
          y: pt.y,
          clientX: event.clientX,
          clientY: event.clientY,
          hex: sampled.hex,
          rgb: sampled.rgb,
        });
      }
      return;
    }

    const active = interactionRef.current;
    if (!active) return;

    const maxW = currentSnapshot.baseCanvas.width;
    const maxH = currentSnapshot.baseCanvas.height;

    if (active.kind === "draw") {
      const updated = updateDraftWithPoint(
        active.draft,
        active.startX,
        active.startY,
        pt.x,
        pt.y,
        event.shiftKey,
        maxW,
        maxH,
      );
      active.draft = updated;
      setDraftAnnotation(updated);
    } else if (active.kind === "crop") {
      setCropRect(normalizeRect(active.startX, active.startY, pt.x, pt.y, event.shiftKey, maxW, maxH));
    } else if (active.kind === "ocrRegion") {
      const nextRect = normalizeRect(active.startX, active.startY, pt.x, pt.y, false, maxW, maxH);
      active.rect = nextRect;
      setCropRect(nextRect);
    } else if (active.kind === "move") {
      const dx = pt.x - active.startX;
      const dy = pt.y - active.startY;
      if (dx !== 0 || dy !== 0) {
        active.changed = true;
      }
      const moved = moveAnnotation(active.origin, dx, dy);
      replaceCurrentAnnotations((list) => list.map((item) => (item.id === active.id ? moved : item)));
    } else if (active.kind === "resize") {
      active.changed = true;
      const resized = resizeAnnotation(active.origin, active.handle, pt.x, pt.y);
      replaceCurrentAnnotations((list) => list.map((item) => (item.id === active.id ? resized : item)));
    }
  };

  const handleCanvasPointerUp = () => {
    const active = interactionRef.current;
    interactionRef.current = null;
    if (!active || !currentSnapshot) return;

    if (active.kind === "ocrRegion") {
      setCropRect(null);
      if (active.rect.width >= 6 && active.rect.height >= 6) {
        const composed = renderComposedCanvas(currentSnapshot.baseCanvas, currentSnapshot.annotations);
        const cropped = cropCanvas(composed, active.rect);
        void runOcrOnCanvas(cropped);
      }
      return;
    }

    if (active.kind === "draw") {
      setDraftAnnotation(null);
      if (isMeaningfulAnnotation(active.draft)) {
        pushSnapshot({
          baseCanvas: currentSnapshot.baseCanvas,
          annotations: [...currentSnapshot.annotations, active.draft],
        });
        setSelectedId(active.draft.id);
      }
    } else if ((active.kind === "move" || active.kind === "resize") && active.changed) {
      const finalAnnotations = currentSnapshot.annotations;
      const beforeAnnotations = finalAnnotations.map((item) =>
        item.id === active.id ? active.origin : item,
      );
      setHistory((prev) => {
        const sliced = prev.slice(0, historyIndex);
        return [
          ...sliced,
          { baseCanvas: currentSnapshot.baseCanvas, annotations: beforeAnnotations },
          { baseCanvas: currentSnapshot.baseCanvas, annotations: finalAnnotations },
        ];
      });
      setHistoryIndex((idx) => idx + 1);
    }
  };

  const handleCanvasDoubleClick = (event: ReactPointerEvent<HTMLCanvasElement>) => {
    if (!currentSnapshot) return;
    const pt = toCanvasPoint(event.clientX, event.clientY);
    const hit = hitTestAnnotation(currentSnapshot.annotations, pt.x, pt.y);
    if (hit && hit.kind === "text") {
      setTool("select");
      setSelectedId(hit.id);
      setTextDraft({ id: hit.id, x: hit.x, y: hit.y, value: hit.text });
    }
  };

  const startHandleResize = (handle: ResizeHandle, event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0 || !selectedAnnotation) return;
    event.stopPropagation();
    interactionRef.current = {
      kind: "resize",
      id: selectedAnnotation.id,
      origin: selectedAnnotation,
      handle,
      changed: false,
    };
  };

  const selectedBoundsPct = useMemo(() => {
    if (!selectedAnnotation || !currentSnapshot || tool !== "select") return null;
    const b = getAnnotationBounds(selectedAnnotation);
    const w = Math.max(1, currentSnapshot.baseCanvas.width);
    const h = Math.max(1, currentSnapshot.baseCanvas.height);
    return {
      left: `${((b.x - 4) / w) * 100}%`,
      top: `${((b.y - 4) / h) * 100}%`,
      width: `${((b.width + 8) / w) * 100}%`,
      height: `${((b.height + 8) / h) * 100}%`,
    };
  }, [currentSnapshot, selectedAnnotation, tool]);

  return (
    <div
      className="editor-container"
      onPointerMove={(event) => {
        if (interactionRef.current?.kind === "resize" && canvasRef.current) {
          handleCanvasPointerMove(event as unknown as ReactPointerEvent<HTMLCanvasElement>);
        }
      }}
      onPointerUp={() => {
        if (interactionRef.current?.kind === "resize") {
          handleCanvasPointerUp();
        }
      }}
    >
      <EditorToolbar
        t={t}
        os={os}
        tool={tool}
        style={style}
        selectedAnnotation={selectedAnnotation}
        canUndo={historyIndex > 0}
        canRedo={historyIndex >= 0 && historyIndex < history.length - 1}
        hasCropSelection={Boolean(cropRect && cropRect.width >= 2 && cropRect.height >= 2)}
        eyedropperFormat={eyedropperFormat}
        pickedColor={pickedColor}
        busy={busy}
        onSelectTool={(nextTool) => {
          setTool(nextTool);
          if (nextTool !== "crop") setCropRect(null);
          if (nextTool !== "eyedropper") setEyedropperCursor(null);
          if (nextTool !== "select") setSelectedId(null);
        }}
        onUpdateStyle={handleUpdateStyle}
        onDeleteSelected={handleDeleteSelected}
        onUndo={handleUndo}
        onRedo={handleRedo}
        onRotate={(dir) => commitBakedTransform((composed) => rotateCanvas90(composed, dir))}
        onOpenTransform={(mode) => setTransformModal(mode)}
        onApplyCrop={handleApplyCrop}
        onCancelCrop={() => {
          setCropRect(null);
          setTool("select");
        }}
        onChangeEyedropperFormat={setEyedropperFormat}
        onCopyColorValue={(value) => void handleCopyColorValue(value)}
        onCopyImage={() => void handleCopyImage()}
        onQuickSave={() => void handleQuickSave()}
        onSaveAs={() => void handleSaveAs()}
        onPinImage={() => void handlePinImage()}
        onStartDragExport={() => void handleStartDragExport()}
        onRunFullOcr={handleRunFullOcr}
        onRunQrScan={() => void handleRunQrScan()}
      />

      {transformModal === "resize" && currentSnapshot && (
        <ResizePopover
          t={t}
          currentWidth={currentSnapshot.baseCanvas.width}
          currentHeight={currentSnapshot.baseCanvas.height}
          onApply={(w, h) => commitBakedTransform((composed) => resizeCanvas(composed, w, h))}
          onClose={() => setTransformModal(null)}
        />
      )}

      {transformModal === "expand" && (
        <ExpandPopover
          t={t}
          onApply={(top, right, bottom, left, fill) =>
            commitBakedTransform((composed) => expandCanvas(composed, top, right, bottom, left, fill))
          }
          onClose={() => setTransformModal(null)}
        />
      )}

      <div className="editor-body">
        <div ref={viewportRef} className="editor-canvas-viewport">
          {currentSnapshot && (
            <div className="editor-canvas-frame">
              <canvas
                ref={canvasRef}
                className={`editor-canvas tool-${tool}`}
                style={canvasDisplayStyle}
                onPointerEnter={(event) => {
                  if (isBrushTool) updateBrushGuide(event.clientX, event.clientY);
                }}
                onPointerDown={handleCanvasPointerDown}
                onPointerMove={handleCanvasPointerMove}
                onPointerUp={handleCanvasPointerUp}
                onPointerLeave={() => {
                  if (tool === "eyedropper") setEyedropperCursor(null);
                  hideBrushGuide();
                }}
                onDoubleClick={handleCanvasDoubleClick}
              />

              {showQrMarkers && detectedQrs.length > 0 && (
                <div className="editor-qr-overlay-layer">
                  {detectedQrs.map((qr, index) => {
                    const baseW = Math.max(1, currentSnapshot.baseCanvas.width);
                    const baseH = Math.max(1, currentSnapshot.baseCanvas.height);
                    const isActive = activeQrIndex === index;
                    return (
                      <div
                        key={`qr-marker-${qr.x}-${qr.y}-${index}`}
                        className={isActive ? "editor-qr-box is-active" : "editor-qr-box"}
                        style={{
                          left: `${(qr.x / baseW) * 100}%`,
                          top: `${(qr.y / baseH) * 100}%`,
                          width: `${(qr.width / baseW) * 100}%`,
                          height: `${(qr.height / baseH) * 100}%`,
                        }}
                      >
                        <button
                          type="button"
                          className="editor-qr-tag"
                          title={`#${index + 1} ${qr.content}`}
                          onMouseEnter={() => setActiveQrIndex(index)}
                          onMouseLeave={() => setActiveQrIndex((prev) => (prev === index ? null : prev))}
                          onClick={(event) => {
                            event.stopPropagation();
                            setActiveQrIndex(index);
                            qrCardRefs.current[index]?.scrollIntoView({
                              block: "nearest",
                              behavior: "smooth",
                            });
                          }}
                        >
                          #{index + 1}
                        </button>
                      </div>
                    );
                  })}
                </div>
              )}

              {selectedBoundsPct && (
                <div className="editor-selection-handles" style={selectedBoundsPct}>
                  {RESIZE_HANDLES.map((handle) => (
                    <div
                      key={handle}
                      className={`resize-handle handle-${handle}`}
                      onPointerDown={(event) => startHandleResize(handle, event)}
                    />
                  ))}
                </div>
              )}

              {textDraft && (
                <textarea
                  autoFocus
                  className="inline-text-editor"
                  style={{
                    left: `${(textDraft.x / Math.max(1, currentSnapshot.baseCanvas.width)) * 100}%`,
                    top: `${(textDraft.y / Math.max(1, currentSnapshot.baseCanvas.height)) * 100}%`,
                    color: style.color,
                    fontFamily: KOREAN_FONT_STACK,
                    backgroundColor:
                      style.textBgColor === "transparent" ? "rgba(17, 19, 23, 0.72)" : style.textBgColor,
                  }}
                  value={textDraft.value}
                  placeholder={t.editor.textPlaceholder}
                  onChange={(event) =>
                    setTextDraft((prev) => (prev ? { ...prev, value: event.target.value } : null))
                  }
                  onBlur={handleCommitTextDraft}
                  onKeyDown={(event) => {
                    if ((event.metaKey || event.ctrlKey) && event.key === "Enter") {
                      event.preventDefault();
                      handleCommitTextDraft();
                    } else if (event.key === "Escape") {
                      event.preventDefault();
                      setTextDraft(null);
                    }
                  }}
                />
              )}
            </div>
          )}
        </div>

        <aside className="editor-inspect-pane" aria-label={t.editor.inspectAria}>
          <section className="inspect-section">
            <div className="inspect-head">
              <span className="inspect-title">
                <QrCodeIcon size={13} />
                <span>{t.editor.qrTitle}</span>
                <span className="inspect-count">{detectedQrs.length}</span>
              </span>
              <div className="inspect-head-actions">
                <button
                  type="button"
                  className={showQrMarkers ? "active" : ""}
                  disabled={detectedQrs.length === 0}
                  title={t.editor.qrMarkersTitle}
                  onClick={() => setShowQrMarkers((visible) => !visible)}
                >
                  {t.editor.qrMarkers}
                </button>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void handleRunQrScan()}
                >
                  {t.editor.qrScan}
                </button>
                <button
                  type="button"
                  disabled={detectedQrs.length === 0}
                  onClick={() => {
                    setDetectedQrs([]);
                    setActiveQrIndex(null);
                  }}
                >
                  {t.editor.clear}
                </button>
              </div>
            </div>
            <div className="inspect-qr-list">
              {detectedQrs.length > 0 ? (
                detectedQrs.map((qr, index) => (
                  <div
                    key={`${qr.x}-${qr.y}-${qr.content}-${index}`}
                    ref={(el) => {
                      qrCardRefs.current[index] = el;
                    }}
                    className={
                      activeQrIndex === index ? "inspect-qr-card is-active" : "inspect-qr-card"
                    }
                    onMouseEnter={() => setActiveQrIndex(index)}
                    onMouseLeave={() => setActiveQrIndex((prev) => (prev === index ? null : prev))}
                    onClick={() => setActiveQrIndex(index)}
                  >
                    <div className="inspect-qr-card-head">
                      <span className="inspect-qr-index">#{index + 1}</span>
                      <span className="inspect-qr-kind">{qr.isUrl ? "URL" : t.editor.qrKindText}</span>
                      <div className="inspect-card-actions">
                        <button
                          type="button"
                          onClick={(event) => {
                            event.stopPropagation();
                            void invoke("copy_text_to_clipboard", { text: qr.content }).then(() =>
                              onNotify(t.editor.qrCopiedOne(index + 1)),
                            );
                          }}
                        >
                          <CopyIcon size={11} />
                          <span>{t.editor.copy}</span>
                        </button>
                        {qr.isUrl && (
                          <button
                            type="button"
                            className="primary"
                            onClick={(event) => {
                              event.stopPropagation();
                              void openUrl(qr.content);
                            }}
                          >
                            {t.editor.open}
                          </button>
                        )}
                      </div>
                    </div>
                    <div className="inspect-qr-value">{qr.content}</div>
                  </div>
                ))
              ) : (
                <div className="inspect-empty">{t.editor.qrEmpty}</div>
              )}
            </div>
            <div className="inspect-footer">
              <button
                type="button"
                className="primary"
                disabled={detectedQrs.length === 0}
                onClick={() => {
                  const joined = detectedQrs.map((qr) => qr.content).join("\n");
                  void invoke("copy_text_to_clipboard", { text: joined }).then(() =>
                    onNotify(t.editor.qrCopiedAll(detectedQrs.length)),
                  );
                }}
              >
                <CopyIcon size={11} />
                <span>
                  {detectedQrs.length > 1 ? t.editor.copyAllCount(detectedQrs.length) : t.editor.copyAll}
                </span>
              </button>
            </div>
          </section>

          <section className="inspect-section inspect-section-grow">
            <div className="inspect-head">
              <span className="inspect-title">
                <ScanTextIcon size={13} />
                <span>{t.editor.ocrTitle}</span>
                <span className="inspect-count">
                  {ocrResult ? t.editor.ocrLinesCount(ocrResult.lines.length) : t.editor.ocrIdle}
                </span>
              </span>
              <div className="inspect-head-actions">
                <button
                  type="button"
                  className={tool === "ocrRegion" ? "active" : ""}
                  disabled={busy}
                  onClick={() => {
                    setTool("ocrRegion");
                    setCropRect(null);
                    setEyedropperCursor(null);
                    setSelectedId(null);
                  }}
                >
                  {t.editor.ocrRegion}
                </button>
                <button
                  type="button"
                  disabled={busy}
                  onClick={handleRunFullOcr}
                >
                  {t.editor.ocrFull}
                </button>
              </div>
            </div>
            <textarea
              className="inspect-textarea"
              value={ocrTextDraft}
              onChange={(event) => setOcrTextDraft(event.target.value)}
              placeholder={t.editor.ocrPlaceholder}
            />
            <div className="inspect-footer">
              <button
                type="button"
                disabled={!ocrResult && ocrTextDraft.length === 0}
                onClick={() => {
                  setOcrResult(null);
                  setOcrTextDraft("");
                }}
              >
                {t.editor.clear}
              </button>
              <button
                type="button"
                className="primary"
                disabled={!ocrTextDraft.trim()}
                onClick={() =>
                  void invoke("copy_text_to_clipboard", { text: ocrTextDraft }).then(() =>
                    onNotify(t.editor.ocrCopied),
                  )
                }
              >
                <CopyIcon size={11} />
                <span>{t.editor.copyText}</span>
              </button>
            </div>
          </section>
        </aside>
      </div>

      {isBrushTool && (
        <div
          ref={brushGuideRef}
          className={`brush-size-guide ${tool === "highlighter" ? "is-highlighter" : "is-pen"}`}
          style={{ ["--brush-color" as string]: style.color }}
        />
      )}

      {tool === "eyedropper" && eyedropperCursor && (
        <div
          className="loupe-panel"
          style={{
            left: `${Math.min(window.innerWidth - 140, eyedropperCursor.clientX + 20)}px`,
            top: `${Math.min(window.innerHeight - 150, eyedropperCursor.clientY + 20)}px`,
          }}
        >
          <canvas
            ref={eyedropperLoupeRef}
            width={EYEDROPPER_LOUPE_SIZE}
            height={EYEDROPPER_LOUPE_SIZE}
          />
          <div className="loupe-meta">
            <span className="loupe-color">
              <i style={{ backgroundColor: eyedropperCursor.hex }} />
              {eyedropperCursor.hex}
            </span>
          </div>
        </div>
      )}

      {currentSnapshot && (
        <footer className="editor-statusbar">
          <span>
            {captureMeta.sourceName} · {currentSnapshot.baseCanvas.width} × {currentSnapshot.baseCanvas.height} px
          </span>
          <span>{t.editor.annotationCount(currentSnapshot.annotations.length)}</span>
        </footer>
      )}
    </div>
  );
}
