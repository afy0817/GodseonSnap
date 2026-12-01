import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type ComponentType,
  type MouseEvent as ReactMouseEvent,
} from "react";
import type { Annotation, ToolStyle, ToolType } from "../editor/types";
import type { UiMessages } from "../i18n";
import {
  ArrowUpRightIcon,
  BlurIcon,
  ChevronDownIcon,
  CopyIcon,
  CounterIcon,
  CropIcon,
  CursorIcon,
  DragExportIcon,
  EllipseIcon,
  ExpandCanvasIcon,
  EyedropperIcon,
  HighlighterIcon,
  LineIcon,
  MosaicIcon,
  PenIcon,
  PinIcon,
  QrCodeIcon,
  RectIcon,
  RedoIcon,
  ResizeIcon,
  RotateCcwIcon,
  RotateCwIcon,
  SaveIcon,
  ScanTextIcon,
  TextIcon,
  TrashIcon,
  UndoIcon,
} from "./Icons";

interface EditorToolbarProps {
  t: UiMessages;
  os?: string;
  tool: ToolType;
  style: ToolStyle;
  selectedAnnotation: Annotation | null;
  canUndo: boolean;
  canRedo: boolean;
  hasCropSelection: boolean;
  eyedropperFormat: "hex" | "rgb";
  pickedColor: { hex: string; rgb: string } | null;
  busy: boolean;
  onSelectTool: (tool: ToolType) => void;
  onUpdateStyle: (patch: Partial<ToolStyle>) => void;
  onDeleteSelected: () => void;
  onUndo: () => void;
  onRedo: () => void;
  onRotate: (dir: "cw" | "ccw") => void;
  onOpenTransform: (mode: "resize" | "expand") => void;
  onApplyCrop: () => void;
  onCancelCrop: () => void;
  onChangeEyedropperFormat: (fmt: "hex" | "rgb") => void;
  onCopyColorValue: (value: string) => void;
  onCopyImage: () => void;
  onQuickSave: () => void;
  onSaveAs: () => void;
  onPinImage: () => void;
  onStartDragExport: () => void;
  onRunFullOcr: () => void;
  onRunQrScan: () => void;
}

type DropdownKey = "draw" | "shape" | "redact" | "transform" | "ocr" | "save";

interface ToolOption<T extends ToolType = ToolType> {
  id: T;
  label: string;
  desc: string;
  Icon: ComponentType<{ size?: number }>;
}

interface TooltipState {
  title: string;
  desc?: string;
  shortcut?: string;
  x: number;
  y: number;
}

interface OpenMenuState {
  key: DropdownKey;
  left: number;
  top: number;
}

const COLOR_PRESETS = ["#ff4757", "#ff9f0a", "#ffd32a", "#2ed573", "#3b82f6", "#ffffff", "#111317"];

export default function EditorToolbar(props: EditorToolbarProps) {
  const {
    t,
    os,
    tool,
    style,
    selectedAnnotation,
    canUndo,
    canRedo,
    hasCropSelection,
    eyedropperFormat,
    pickedColor,
    busy,
  } = props;
  const tb = t.toolbar;
  const isMac = os === "macos";
  const undoKey = isMac ? "⌘Z" : "Ctrl+Z";
  const redoKey = isMac ? "⌘⇧Z" : "Ctrl+Shift+Z";
  const copyKey = isMac ? "⌘C" : "Ctrl+C";
  const saveKey = isMac ? "⌘S" : "Ctrl+S";

  const drawOptions = useMemo<ToolOption<"pen" | "highlighter">[]>(
    () => [
      { id: "pen", label: tb.pen, desc: tb.penDesc, Icon: PenIcon },
      { id: "highlighter", label: tb.highlighter, desc: tb.highlighterDesc, Icon: HighlighterIcon },
    ],
    [tb],
  );

  const shapeOptions = useMemo<ToolOption<"arrow" | "line" | "rect" | "ellipse">[]>(
    () => [
      { id: "arrow", label: tb.arrow, desc: tb.arrowDesc, Icon: ArrowUpRightIcon },
      { id: "line", label: tb.line, desc: tb.lineDesc, Icon: LineIcon },
      { id: "rect", label: tb.rect, desc: tb.rectDesc, Icon: RectIcon },
      { id: "ellipse", label: tb.ellipse, desc: tb.ellipseDesc, Icon: EllipseIcon },
    ],
    [tb],
  );

  const redactOptions = useMemo<ToolOption<"mosaic" | "blur">[]>(
    () => [
      { id: "mosaic", label: tb.mosaic, desc: tb.mosaicDesc, Icon: MosaicIcon },
      { id: "blur", label: tb.blur, desc: tb.blurDesc, Icon: BlurIcon },
    ],
    [tb],
  );

  const [tooltip, setTooltip] = useState<TooltipState | null>(null);
  const [openMenu, setOpenMenu] = useState<OpenMenuState | null>(null);
  const [lastDrawTool, setLastDrawTool] = useState<"pen" | "highlighter">("pen");
  const [lastShapeTool, setLastShapeTool] = useState<"arrow" | "line" | "rect" | "ellipse">("arrow");
  const [lastRedactTool, setLastRedactTool] = useState<"mosaic" | "blur">("mosaic");
  const dockRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (tool === "pen" || tool === "highlighter") {
      setLastDrawTool(tool);
    } else if (tool === "arrow" || tool === "line" || tool === "rect" || tool === "ellipse") {
      setLastShapeTool(tool);
    } else if (tool === "mosaic" || tool === "blur") {
      setLastRedactTool(tool);
    }
  }, [tool]);

  useEffect(() => {
    if (!openMenu) return;
    function handleOutsidePointerDown(event: PointerEvent) {
      if (dockRef.current && !dockRef.current.contains(event.target as Node)) {
        setOpenMenu(null);
      }
    }
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        setOpenMenu(null);
      }
    }
    window.addEventListener("pointerdown", handleOutsidePointerDown);
    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("pointerdown", handleOutsidePointerDown);
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [openMenu]);

  const showTooltip = (
    event: ReactMouseEvent<HTMLElement>,
    title: string,
    desc?: string,
    shortcut?: string,
  ) => {
    if (openMenu) return;
    const rect = event.currentTarget.getBoundingClientRect();
    const centerX = rect.left + rect.width / 2;
    const clampedX = Math.max(96, Math.min(window.innerWidth - 96, centerX));
    setTooltip({
      title,
      desc,
      shortcut,
      x: clampedX,
      y: rect.bottom + 6,
    });
  };

  const hideTooltip = () => setTooltip(null);

  const toggleMenu = (key: DropdownKey, event: ReactMouseEvent<HTMLElement>) => {
    hideTooltip();
    if (openMenu?.key === key) {
      setOpenMenu(null);
      return;
    }
    const rect = event.currentTarget.getBoundingClientRect();
    const menuW = key === "shape" ? 204 : 188;
    const left = Math.max(8, Math.min(window.innerWidth - menuW - 8, rect.left));
    setOpenMenu({ key, left, top: rect.bottom + 5 });
  };

  const activeDrawOption = drawOptions.find((item) => item.id === lastDrawTool) ?? drawOptions[0];
  const activeShapeOption =
    shapeOptions.find((item) => item.id === lastShapeTool) ?? shapeOptions[0];
  const activeRedactOption =
    redactOptions.find((item) => item.id === lastRedactTool) ?? redactOptions[0];

  const isDrawActive = tool === "pen" || tool === "highlighter";
  const isShapeActive =
    tool === "arrow" || tool === "line" || tool === "rect" || tool === "ellipse";
  const isRedactActive = tool === "mosaic" || tool === "blur";

  const activeKind = selectedAnnotation ? selectedAnnotation.kind : tool;
  const canUseColor =
    activeKind === "arrow" ||
    activeKind === "line" ||
    activeKind === "rect" ||
    activeKind === "ellipse" ||
    activeKind === "pen" ||
    activeKind === "highlighter" ||
    activeKind === "text" ||
    activeKind === "counter";

  const canUseStroke =
    activeKind === "arrow" ||
    activeKind === "line" ||
    activeKind === "rect" ||
    activeKind === "ellipse" ||
    activeKind === "pen" ||
    activeKind === "highlighter";

  const sizeControl = (() => {
    if (canUseStroke) {
      return {
        enabled: true,
        label: tb.propStroke,
        min: 1,
        max: 20,
        value: style.strokeWidth,
        display: `${style.strokeWidth}px`,
        onChange: (value: number) => props.onUpdateStyle({ strokeWidth: value }),
      };
    }
    if (activeKind === "text") {
      return {
        enabled: true,
        label: tb.propSize,
        min: 12,
        max: 96,
        value: style.fontSize,
        display: `${style.fontSize}px`,
        onChange: (value: number) => props.onUpdateStyle({ fontSize: value }),
      };
    }
    if (activeKind === "mosaic") {
      return {
        enabled: true,
        label: tb.propBlock,
        min: 6,
        max: 40,
        value: style.mosaicBlockSize,
        display: `${style.mosaicBlockSize}px`,
        onChange: (value: number) => props.onUpdateStyle({ mosaicBlockSize: value }),
      };
    }
    if (activeKind === "blur") {
      return {
        enabled: true,
        label: tb.propBlur,
        min: 2,
        max: 32,
        value: style.blurRadius,
        display: `${style.blurRadius}px`,
        onChange: (value: number) => props.onUpdateStyle({ blurRadius: value }),
      };
    }
    return {
      enabled: false,
      label: tb.propStroke,
      min: 1,
      max: 20,
      value: style.strokeWidth,
      display: "—",
      onChange: () => {},
    };
  })();

  const DrawIcon = activeDrawOption.Icon;
  const ShapeIcon = activeShapeOption.Icon;
  const RedactIcon = activeRedactOption.Icon;

  return (
    <div ref={dockRef} className="editor-floating-dock" onMouseLeave={hideTooltip}>
      <div
        className="editor-ribbon-row"
        onScroll={() => {
          hideTooltip();
          setOpenMenu(null);
        }}
      >
        <div className="ribbon-group" role="group" aria-label={tb.groupTools}>
          <div className="ribbon-group-items">
            <button
              type="button"
              className={tool === "select" ? "tool-tile active" : "tool-tile"}
              aria-label={tb.select}
              onMouseEnter={(e) => showTooltip(e, tb.selectTitle, tb.selectDesc)}
              onMouseLeave={hideTooltip}
              onClick={() => {
                setOpenMenu(null);
                props.onSelectTool("select");
              }}
            >
              <CursorIcon size={14} />
              <span>{tb.select}</span>
            </button>

            <button
              type="button"
              className={
                isDrawActive || openMenu?.key === "draw"
                  ? "tool-tile tool-dropdown-btn active"
                  : "tool-tile tool-dropdown-btn"
              }
              aria-haspopup="menu"
              aria-expanded={openMenu?.key === "draw"}
              onMouseEnter={(e) => showTooltip(e, tb.drawTitle, tb.drawDesc)}
              onMouseLeave={hideTooltip}
              onClick={(e) => toggleMenu("draw", e)}
            >
              <DrawIcon size={14} />
              <span className="tool-tile-label-caret">
                {activeDrawOption.label}
                <ChevronDownIcon size={9} />
              </span>
            </button>

            <button
              type="button"
              className={tool === "text" ? "tool-tile active" : "tool-tile"}
              aria-label={tb.text}
              onMouseEnter={(e) => showTooltip(e, tb.text, tb.textDesc)}
              onMouseLeave={hideTooltip}
              onClick={() => {
                setOpenMenu(null);
                props.onSelectTool("text");
              }}
            >
              <TextIcon size={14} />
              <span>{tb.text}</span>
            </button>

            <button
              type="button"
              className={tool === "counter" ? "tool-tile active" : "tool-tile"}
              aria-label={tb.counter}
              onMouseEnter={(e) => showTooltip(e, tb.counterTitle, tb.counterDesc)}
              onMouseLeave={hideTooltip}
              onClick={() => {
                setOpenMenu(null);
                props.onSelectTool("counter");
              }}
            >
              <CounterIcon size={14} />
              <span>{tb.counter}</span>
            </button>

            <button
              type="button"
              className={
                isRedactActive || openMenu?.key === "redact"
                  ? "tool-tile tool-dropdown-btn active"
                  : "tool-tile tool-dropdown-btn"
              }
              aria-haspopup="menu"
              aria-expanded={openMenu?.key === "redact"}
              onMouseEnter={(e) => showTooltip(e, tb.redactTitle, tb.redactDesc)}
              onMouseLeave={hideTooltip}
              onClick={(e) => toggleMenu("redact", e)}
            >
              <RedactIcon size={14} />
              <span className="tool-tile-label-caret">
                {activeRedactOption.label}
                <ChevronDownIcon size={9} />
              </span>
            </button>

            <button
              type="button"
              className={tool === "eyedropper" ? "tool-tile active" : "tool-tile"}
              aria-label={tb.eyedropper}
              onMouseEnter={(e) => showTooltip(e, tb.eyedropperTitle, tb.eyedropperDesc)}
              onMouseLeave={hideTooltip}
              onClick={() => {
                setOpenMenu(null);
                props.onSelectTool("eyedropper");
              }}
            >
              <EyedropperIcon size={14} />
              <span>{tb.eyedropper}</span>
            </button>
          </div>
          <span className="ribbon-caption">{tb.groupTools}</span>
        </div>

        <span className="ribbon-sep" />

        <div className="ribbon-group" role="group" aria-label={tb.groupShapes}>
          <div className="ribbon-group-items">
            <button
              type="button"
              className={
                isShapeActive || openMenu?.key === "shape"
                  ? "tool-tile tool-dropdown-btn active"
                  : "tool-tile tool-dropdown-btn"
              }
              aria-haspopup="menu"
              aria-expanded={openMenu?.key === "shape"}
              onMouseEnter={(e) => showTooltip(e, tb.shapesTitle, tb.shapesDesc)}
              onMouseLeave={hideTooltip}
              onClick={(e) => toggleMenu("shape", e)}
            >
              <ShapeIcon size={14} />
              <span className="tool-tile-label-caret">
                {activeShapeOption.label}
                <ChevronDownIcon size={9} />
              </span>
            </button>
          </div>
          <span className="ribbon-caption">{tb.groupShapes}</span>
        </div>

        <span className="ribbon-sep" />

        <div className="ribbon-group" role="group" aria-label={tb.groupImage}>
          <div className="ribbon-group-items">
            <span
              className="tool-tile-wrap"
              onMouseEnter={(e) => showTooltip(e, tb.undoTitle, tb.undoDesc, undoKey)}
              onMouseLeave={hideTooltip}
            >
              <button
                type="button"
                className="tool-tile"
                aria-label={tb.undoTitle}
                disabled={!canUndo}
                onClick={() => {
                  setOpenMenu(null);
                  props.onUndo();
                }}
              >
                <UndoIcon size={14} />
                <span>{tb.undo}</span>
              </button>
            </span>

            <span
              className="tool-tile-wrap"
              onMouseEnter={(e) => showTooltip(e, tb.redoTitle, tb.redoDesc, redoKey)}
              onMouseLeave={hideTooltip}
            >
              <button
                type="button"
                className="tool-tile"
                aria-label={tb.redoTitle}
                disabled={!canRedo}
                onClick={() => {
                  setOpenMenu(null);
                  props.onRedo();
                }}
              >
                <RedoIcon size={14} />
                <span>{tb.redo}</span>
              </button>
            </span>

            <button
              type="button"
              className={tool === "crop" ? "tool-tile active" : "tool-tile"}
              aria-label={tb.crop}
              onMouseEnter={(e) => showTooltip(e, tb.cropTitle, tb.cropDesc)}
              onMouseLeave={hideTooltip}
              onClick={() => {
                setOpenMenu(null);
                props.onSelectTool("crop");
              }}
            >
              <CropIcon size={14} />
              <span>{tb.crop}</span>
            </button>

            <button
              type="button"
              className={
                openMenu?.key === "transform"
                  ? "tool-tile tool-dropdown-btn active"
                  : "tool-tile tool-dropdown-btn"
              }
              aria-haspopup="menu"
              aria-expanded={openMenu?.key === "transform"}
              onMouseEnter={(e) => showTooltip(e, tb.transformTitle, tb.transformDesc)}
              onMouseLeave={hideTooltip}
              onClick={(e) => toggleMenu("transform", e)}
            >
              <ResizeIcon size={14} />
              <span className="tool-tile-label-caret">
                {tb.transform}
                <ChevronDownIcon size={9} />
              </span>
            </button>
          </div>
          <span className="ribbon-caption">{tb.groupImage}</span>
        </div>

        <span className="ribbon-sep" />

        <div className="ribbon-group" role="group" aria-label={tb.groupRecognize}>
          <div className="ribbon-group-items">
            <span
              className="tool-tile-wrap"
              onMouseEnter={(e) => showTooltip(e, tb.ocrTitle, tb.ocrDesc)}
              onMouseLeave={hideTooltip}
            >
              <button
                type="button"
                className={
                  tool === "ocrRegion" || openMenu?.key === "ocr"
                    ? "tool-tile tool-dropdown-btn active"
                    : "tool-tile tool-dropdown-btn"
                }
                disabled={busy}
                aria-haspopup="menu"
                aria-expanded={openMenu?.key === "ocr"}
                onClick={(e) => toggleMenu("ocr", e)}
              >
                <ScanTextIcon size={14} />
                <span className="tool-tile-label-caret">
                  OCR
                  <ChevronDownIcon size={9} />
                </span>
              </button>
            </span>

            <span
              className="tool-tile-wrap"
              onMouseEnter={(e) => showTooltip(e, tb.qrTitle, tb.qrDesc)}
              onMouseLeave={hideTooltip}
            >
              <button
                type="button"
                className="tool-tile"
                disabled={busy}
                onClick={() => {
                  setOpenMenu(null);
                  props.onRunQrScan();
                }}
              >
                <QrCodeIcon size={14} />
                <span>QR</span>
              </button>
            </span>
          </div>
          <span className="ribbon-caption">{tb.groupRecognize}</span>
        </div>

        <div className="ribbon-group ribbon-right" role="group" aria-label={tb.groupExport}>
          <div className="ribbon-group-items">
            <span
              className="tool-tile-wrap"
              onMouseEnter={(e) => showTooltip(e, tb.dragTitle, tb.dragDesc)}
              onMouseLeave={hideTooltip}
            >
              <button
                type="button"
                className="tool-tile drag-handle-btn"
                disabled={busy}
                aria-label={tb.dragTitle}
                onPointerDown={(event) => {
                  if (event.button !== 0) return;
                  event.preventDefault();
                  hideTooltip();
                  setOpenMenu(null);
                  props.onStartDragExport();
                }}
              >
                <DragExportIcon size={14} />
                <span>{tb.drag}</span>
              </button>
            </span>

            <span
              className="tool-tile-wrap"
              onMouseEnter={(e) => showTooltip(e, tb.pinTitle, tb.pinDesc)}
              onMouseLeave={hideTooltip}
            >
              <button
                type="button"
                className="tool-tile"
                aria-label={tb.pinTitle}
                disabled={busy}
                onClick={() => {
                  setOpenMenu(null);
                  props.onPinImage();
                }}
              >
                <PinIcon size={14} />
                <span>{tb.pin}</span>
              </button>
            </span>

            <span
              className="tool-tile-wrap"
              onMouseEnter={(e) => showTooltip(e, tb.copyTitle, tb.copyDesc, copyKey)}
              onMouseLeave={hideTooltip}
            >
              <button
                type="button"
                className="tool-tile"
                disabled={busy}
                onClick={() => {
                  setOpenMenu(null);
                  props.onCopyImage();
                }}
              >
                <CopyIcon size={14} />
                <span>{tb.copy}</span>
              </button>
            </span>

            <span
              className="tool-tile-wrap"
              onMouseEnter={(e) => showTooltip(e, tb.saveTitle, tb.saveDesc, saveKey)}
              onMouseLeave={hideTooltip}
            >
              <button
                type="button"
                className={
                  openMenu?.key === "save"
                    ? "tool-tile tool-dropdown-btn primary active"
                    : "tool-tile tool-dropdown-btn primary"
                }
                disabled={busy}
                aria-haspopup="menu"
                aria-expanded={openMenu?.key === "save"}
                onClick={(e) => toggleMenu("save", e)}
              >
                <SaveIcon size={14} />
                <span className="tool-tile-label-caret">
                  {tb.save}
                  <ChevronDownIcon size={9} />
                </span>
              </button>
            </span>
          </div>
          <span className="ribbon-caption">{tb.groupExport}</span>
        </div>
      </div>

      {openMenu && (
        <div
          className={
            openMenu.key === "shape" ? "toolbar-dropdown toolbar-dropdown-grid" : "toolbar-dropdown"
          }
          role="menu"
          style={{ left: `${openMenu.left}px`, top: `${openMenu.top}px` }}
        >
          {openMenu.key === "draw" &&
            drawOptions.map(({ id, label, desc, Icon }) => (
              <button
                key={id}
                type="button"
                role="menuitemradio"
                aria-checked={tool === id}
                className={tool === id ? "dropdown-item active" : "dropdown-item"}
                onClick={() => {
                  props.onSelectTool(id);
                  setOpenMenu(null);
                }}
              >
                <Icon size={15} />
                <span className="dropdown-item-text">
                  <strong>{label}</strong>
                  <small>{desc}</small>
                </span>
              </button>
            ))}

          {openMenu.key === "shape" &&
            shapeOptions.map(({ id, label, desc, Icon }) => (
              <button
                key={id}
                type="button"
                role="menuitemradio"
                aria-checked={tool === id}
                className={tool === id ? "dropdown-grid-item active" : "dropdown-grid-item"}
                title={desc}
                onClick={() => {
                  props.onSelectTool(id);
                  setOpenMenu(null);
                }}
              >
                <Icon size={16} />
                <span>{label}</span>
              </button>
            ))}

          {openMenu.key === "redact" &&
            redactOptions.map(({ id, label, desc, Icon }) => (
              <button
                key={id}
                type="button"
                role="menuitemradio"
                aria-checked={tool === id}
                className={tool === id ? "dropdown-item active" : "dropdown-item"}
                onClick={() => {
                  props.onSelectTool(id);
                  setOpenMenu(null);
                }}
              >
                <Icon size={15} />
                <span className="dropdown-item-text">
                  <strong>{label}</strong>
                  <small>{desc}</small>
                </span>
              </button>
            ))}

          {openMenu.key === "transform" && (
            <>
              <button
                type="button"
                role="menuitem"
                className="dropdown-item"
                onClick={() => {
                  props.onRotate("ccw");
                  setOpenMenu(null);
                }}
              >
                <RotateCcwIcon size={15} />
                <span className="dropdown-item-text">
                  <strong>{tb.rotateCcw}</strong>
                  <small>{tb.rotateCcwDesc}</small>
                </span>
              </button>
              <button
                type="button"
                role="menuitem"
                className="dropdown-item"
                onClick={() => {
                  props.onRotate("cw");
                  setOpenMenu(null);
                }}
              >
                <RotateCwIcon size={15} />
                <span className="dropdown-item-text">
                  <strong>{tb.rotateCw}</strong>
                  <small>{tb.rotateCwDesc}</small>
                </span>
              </button>
              <span className="dropdown-divider" />
              <button
                type="button"
                role="menuitem"
                className="dropdown-item"
                onClick={() => {
                  props.onOpenTransform("resize");
                  setOpenMenu(null);
                }}
              >
                <ResizeIcon size={15} />
                <span className="dropdown-item-text">
                  <strong>{tb.resize}</strong>
                  <small>{tb.resizeDesc}</small>
                </span>
              </button>
              <button
                type="button"
                role="menuitem"
                className="dropdown-item"
                onClick={() => {
                  props.onOpenTransform("expand");
                  setOpenMenu(null);
                }}
              >
                <ExpandCanvasIcon size={15} />
                <span className="dropdown-item-text">
                  <strong>{tb.expand}</strong>
                  <small>{tb.expandDesc}</small>
                </span>
              </button>
            </>
          )}

          {openMenu.key === "ocr" && (
            <>
              <button
                type="button"
                role="menuitemradio"
                aria-checked={tool === "ocrRegion"}
                className={tool === "ocrRegion" ? "dropdown-item active" : "dropdown-item"}
                onClick={() => {
                  props.onSelectTool("ocrRegion");
                  setOpenMenu(null);
                }}
              >
                <ScanTextIcon size={15} />
                <span className="dropdown-item-text">
                  <strong>{tb.ocrRegion}</strong>
                  <small>{tb.ocrRegionDesc}</small>
                </span>
              </button>
              <button
                type="button"
                role="menuitem"
                className="dropdown-item"
                onClick={() => {
                  props.onRunFullOcr();
                  setOpenMenu(null);
                }}
              >
                <ScanTextIcon size={15} />
                <span className="dropdown-item-text">
                  <strong>{tb.ocrFull}</strong>
                  <small>{tb.ocrFullDesc}</small>
                </span>
              </button>
            </>
          )}

          {openMenu.key === "save" && (
            <>
              <button
                type="button"
                role="menuitem"
                className="dropdown-item"
                onClick={() => {
                  props.onQuickSave();
                  setOpenMenu(null);
                }}
              >
                <SaveIcon size={15} />
                <span className="dropdown-item-text">
                  <strong>{tb.quickSave}</strong>
                  <small>{tb.quickSaveDesc(saveKey)}</small>
                </span>
              </button>
              <button
                type="button"
                role="menuitem"
                className="dropdown-item"
                onClick={() => {
                  props.onSaveAs();
                  setOpenMenu(null);
                }}
              >
                <SaveIcon size={15} />
                <span className="dropdown-item-text">
                  <strong>{tb.saveAs}</strong>
                  <small>{tb.saveAsDesc}</small>
                </span>
              </button>
            </>
          )}
        </div>
      )}

      {tooltip && !openMenu && (
        <div
          className="toolbar-tooltip"
          role="tooltip"
          style={{ left: `${tooltip.x}px`, top: `${tooltip.y}px` }}
        >
          <div className="toolbar-tooltip-head">
            <strong>{tooltip.title}</strong>
            {tooltip.shortcut && <kbd className="toolbar-tooltip-kbd">{tooltip.shortcut}</kbd>}
          </div>
          {tooltip.desc && <span className="toolbar-tooltip-desc">{tooltip.desc}</span>}
        </div>
      )}

      <div className="editor-props-row">
        <div className={canUseColor ? "prop-group" : "prop-group is-disabled"}>
          <span className="prop-label">{tb.propColor}</span>
          {COLOR_PRESETS.map((hex) => (
            <button
              key={hex}
              type="button"
              disabled={!canUseColor}
              className={canUseColor && style.color.toLowerCase() === hex ? "swatch active" : "swatch"}
              style={{ backgroundColor: hex }}
              aria-label={hex}
              onClick={() => props.onUpdateStyle({ color: hex })}
            />
          ))}
          <input
            type="color"
            className="color-input"
            disabled={!canUseColor}
            value={style.color}
            onChange={(event) => props.onUpdateStyle({ color: event.target.value })}
          />
        </div>

        <span className="toolbar-divider" />

        <label
          className={
            sizeControl.enabled
              ? "prop-group prop-slider-group"
              : "prop-group prop-slider-group is-disabled"
          }
        >
          <span className="prop-label prop-label-fixed">{sizeControl.label}</span>
          <input
            type="range"
            min={sizeControl.min}
            max={sizeControl.max}
            disabled={!sizeControl.enabled}
            value={sizeControl.value}
            onChange={(event) => sizeControl.onChange(Number(event.target.value))}
          />
          <span className="prop-value">{sizeControl.display}</span>
        </label>

        {activeKind === "text" && (
          <>
            <span className="toolbar-divider" />
            <label className="prop-group">
              <span className="prop-label">{tb.propOutline}</span>
              <input
                type="color"
                className="color-input"
                value={style.textStrokeColor === "transparent" ? "#111317" : style.textStrokeColor}
                onChange={(event) => props.onUpdateStyle({ textStrokeColor: event.target.value })}
              />
              <input
                type="range"
                min={0}
                max={8}
                value={style.textStrokeWidth}
                onChange={(event) =>
                  props.onUpdateStyle({ textStrokeWidth: Number(event.target.value) })
                }
              />
            </label>
            <label className="prop-group">
              <span className="prop-label">{tb.propBg}</span>
              <select
                value={style.textBgColor === "transparent" ? "transparent" : "solid"}
                onChange={(event) =>
                  props.onUpdateStyle({
                    textBgColor: event.target.value === "transparent" ? "transparent" : "#111317",
                  })
                }
              >
                <option value="transparent">{tb.propBgNone}</option>
                <option value="solid">{tb.propBgSolid}</option>
              </select>
              {style.textBgColor !== "transparent" && (
                <input
                  type="color"
                  className="color-input"
                  value={style.textBgColor}
                  onChange={(event) => props.onUpdateStyle({ textBgColor: event.target.value })}
                />
              )}
            </label>
          </>
        )}

        {tool === "crop" && (
          <>
            <span className="toolbar-divider" />
            <div className="prop-group">
              <button
                type="button"
                className="primary"
                disabled={!hasCropSelection}
                onClick={props.onApplyCrop}
              >
                {tb.applyCrop}
              </button>
              <button type="button" onClick={props.onCancelCrop}>
                {tb.cancel}
              </button>
            </div>
          </>
        )}

        {tool === "ocrRegion" && (
          <>
            <span className="toolbar-divider" />
            <div className="prop-group">
              <span className="prop-label">{tb.ocrRegionHint}</span>
            </div>
          </>
        )}

        {tool === "eyedropper" && (
          <>
            <span className="toolbar-divider" />
            <div className="prop-group">
              <span className="prop-label">{tb.propFormat}</span>
              <button
                type="button"
                className={eyedropperFormat === "hex" ? "active" : ""}
                onClick={() => props.onChangeEyedropperFormat("hex")}
              >
                HEX
              </button>
              <button
                type="button"
                className={eyedropperFormat === "rgb" ? "active" : ""}
                onClick={() => props.onChangeEyedropperFormat("rgb")}
              >
                RGB
              </button>
              {pickedColor && (
                <>
                  <span className="picked-chip">
                    <i style={{ backgroundColor: pickedColor.hex }} />
                    {pickedColor.hex}
                  </span>
                  <button type="button" onClick={() => props.onCopyColorValue(pickedColor.hex)}>
                    {tb.copyHex}
                  </button>
                  <button type="button" onClick={() => props.onCopyColorValue(pickedColor.rgb)}>
                    {tb.copyRgb}
                  </button>
                </>
              )}
            </div>
          </>
        )}

        <div className="prop-group prop-right">
          <span
            className="tool-tile-wrap"
            onMouseEnter={(e) => showTooltip(e, tb.deleteTitle, tb.deleteDesc, "Delete")}
            onMouseLeave={hideTooltip}
          >
            <button
              type="button"
              className="danger-btn"
              disabled={!selectedAnnotation}
              onClick={props.onDeleteSelected}
            >
              <TrashIcon size={12} />
              <span>{tb.delete}</span>
            </button>
          </span>
        </div>
      </div>
    </div>
  );
}
