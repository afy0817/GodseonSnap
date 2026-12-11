import type { OverlayMode, WindowOverlayRect } from "./types.ts";

export interface PixelRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export type ResizeHandle = "nw" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w";

export function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max);
}

export function normalizeRect(
  startX: number,
  startY: number,
  endX: number,
  endY: number,
  squareLock: boolean,
  maxWidth: number,
  maxHeight: number,
): PixelRect {
  const sx = clamp(Math.round(startX), 0, maxWidth);
  const sy = clamp(Math.round(startY), 0, maxHeight);
  let ex = clamp(Math.round(endX), 0, maxWidth);
  let ey = clamp(Math.round(endY), 0, maxHeight);

  if (squareLock) {
    const dx = ex - sx;
    const dy = ey - sy;
    const maxAllowedX = dx >= 0 ? maxWidth - sx : sx;
    const maxAllowedY = dy >= 0 ? maxHeight - sy : sy;
    const side = Math.min(Math.max(Math.abs(dx), Math.abs(dy)), maxAllowedX, maxAllowedY);
    ex = sx + (dx >= 0 ? side : -side);
    ey = sy + (dy >= 0 ? side : -side);
  }

  const x = Math.min(sx, ex);
  const y = Math.min(sy, ey);
  const width = Math.abs(ex - sx);
  const height = Math.abs(ey - sy);
  return { x, y, width, height };
}

export function nudgeRect(
  rect: PixelRect,
  dx: number,
  dy: number,
  maxWidth: number,
  maxHeight: number,
): PixelRect {
  const maxX = Math.max(0, maxWidth - rect.width);
  const maxY = Math.max(0, maxHeight - rect.height);
  return {
    x: clamp(rect.x + dx, 0, maxX),
    y: clamp(rect.y + dy, 0, maxY),
    width: rect.width,
    height: rect.height,
  };
}

export function resizeRectByDelta(
  rect: PixelRect,
  dw: number,
  dh: number,
  maxWidth: number,
  maxHeight: number,
): PixelRect {
  const maxW = Math.max(1, maxWidth - rect.x);
  const maxH = Math.max(1, maxHeight - rect.y);
  return {
    x: rect.x,
    y: rect.y,
    width: clamp(rect.width + dw, 1, maxW),
    height: clamp(rect.height + dh, 1, maxH),
  };
}

export function resizeRectFromHandle(
  origin: PixelRect,
  handle: ResizeHandle,
  cursorX: number,
  cursorY: number,
  squareLock: boolean,
  maxWidth: number,
  maxHeight: number,
): PixelRect {
  let left = origin.x;
  let top = origin.y;
  let right = origin.x + origin.width;
  let bottom = origin.y + origin.height;

  const cx = clamp(Math.round(cursorX), 0, maxWidth);
  const cy = clamp(Math.round(cursorY), 0, maxHeight);

  if (handle.includes("w")) left = cx;
  if (handle.includes("e")) right = cx;
  if (handle.includes("n")) top = cy;
  if (handle.includes("s")) bottom = cy;

  const isCorner = handle.length === 2;
  if (squareLock && isCorner) {
    const anchorX = handle.includes("w") ? origin.x + origin.width : origin.x;
    const anchorY = handle.includes("n") ? origin.y + origin.height : origin.y;
    return normalizeRect(anchorX, anchorY, cx, cy, true, maxWidth, maxHeight);
  }

  const x = Math.min(left, right);
  const y = Math.min(top, bottom);
  return {
    x,
    y,
    width: Math.max(1, Math.abs(right - left)),
    height: Math.max(1, Math.abs(bottom - top)),
  };
}

export function hitTestWindow(
  windows: readonly WindowOverlayRect[],
  pixelX: number,
  pixelY: number,
): WindowOverlayRect | null {
  for (const win of windows) {
    const withinX = pixelX >= win.pixelX && pixelX <= win.pixelX + win.pixelWidth;
    const withinY = pixelY >= win.pixelY && pixelY <= win.pixelY + win.pixelHeight;
    if (withinX && withinY) {
      return win;
    }
  }
  return null;
}

export function clampLoupeZoom(zoom: number): number {
  return clamp(Math.round(zoom), 4, 16);
}

export function shouldShowOverlayToolbar(
  mode: OverlayMode,
  selection: PixelRect | null,
): boolean {
  const isRectMode = mode === "region" || mode === "record_region";
  return !(isRectMode && selection !== null);
}

export function rgbToHex(r: number, g: number, b: number): string {
  const toHex = (channel: number) => clamp(Math.round(channel), 0, 255).toString(16).padStart(2, "0");
  return `#${toHex(r)}${toHex(g)}${toHex(b)}`.toUpperCase();
}

export interface ShortcutKeyInput {
  key: string;
  code: string;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

const MODIFIER_KEYS = new Set(["Control", "Meta", "Alt", "Shift", "AltGraph"]);
const STANDALONE_KEY_TOKENS = new Set([
  "PrintScreen",
  "F1",
  "F2",
  "F3",
  "F4",
  "F5",
  "F6",
  "F7",
  "F8",
  "F9",
  "F10",
  "F11",
  "F12",
]);

export function formatAcceleratorFromKeyInput(
  input: ShortcutKeyInput,
  os?: string,
): string | null {
  if (MODIFIER_KEYS.has(input.key)) {
    return null;
  }

  const modifiers: string[] = [];
  if (os === "macos") {
    if (input.metaKey) {
      modifiers.push("Command");
    }
    if (input.ctrlKey) {
      modifiers.push("Control");
    }
    if (input.altKey) {
      modifiers.push("Option");
    }
  } else if (os === "windows" || os === "linux") {
    if (input.ctrlKey) {
      modifiers.push("Ctrl");
    }
    if (input.metaKey) {
      modifiers.push("Super");
    }
    if (input.altKey) {
      modifiers.push("Alt");
    }
  } else {
    if (input.metaKey || input.ctrlKey) {
      modifiers.push("CommandOrControl");
    }
    if (input.altKey) {
      modifiers.push("Alt");
    }
  }
  if (input.shiftKey) {
    modifiers.push("Shift");
  }

  const keyToken = normalizeKeyToken(input.code, input.key);
  if (!keyToken) {
    return null;
  }
  if (modifiers.length === 0 && !STANDALONE_KEY_TOKENS.has(keyToken)) {
    return null;
  }
  return modifiers.length > 0 ? [...modifiers, keyToken].join("+") : keyToken;
}

function normalizeKeyToken(code: string, key: string): string | null {
  if (code === "PrintScreen" || key === "PrintScreen") {
    return "PrintScreen";
  }
  if (code.startsWith("Digit") && code.length === 6) {
    return code.slice(5);
  }
  if (code.startsWith("Key") && code.length === 4) {
    return code.slice(3).toUpperCase();
  }
  if (/^F([1-9]|1[0-2])$/.test(code)) {
    return code;
  }
  if (key.length === 1 && /[a-zA-Z0-9]/.test(key)) {
    return key.toUpperCase();
  }
  switch (code) {
    case "Space":
      return "Space";
    case "Minus":
      return "Minus";
    case "Equal":
      return "Equal";
    case "BracketLeft":
      return "BracketLeft";
    case "BracketRight":
      return "BracketRight";
    default:
      return null;
  }
}
