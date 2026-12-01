import type { ResizeHandle } from "../overlayMath.ts";
import type { Annotation, Point, RectBounds } from "./types.ts";

export function distanceToSegment(px: number, py: number, x1: number, y1: number, x2: number, y2: number): number {
  const dx = x2 - x1;
  const dy = y2 - y1;
  const lenSq = dx * dx + dy * dy;
  if (lenSq === 0) {
    return Math.hypot(px - x1, py - y1);
  }
  const t = Math.min(1, Math.max(0, ((px - x1) * dx + (py - y1) * dy) / lenSq));
  return Math.hypot(px - (x1 + t * dx), py - (y1 + t * dy));
}

export function estimateTextBounds(text: string, x: number, y: number, fontSize: number): RectBounds {
  const lines = (text.length > 0 ? text : " ").split("\n");
  const maxUnits = lines.reduce((acc, cur) => {
    let units = 0;
    for (const ch of cur) {
      units += ch.charCodeAt(0) > 255 ? 1.0 : 0.62;
    }
    return Math.max(acc, units);
  }, 1);
  const padX = Math.max(8, Math.round(fontSize * 0.25));
  const padY = Math.max(6, Math.round(fontSize * 0.2));
  const lineHeight = Math.round(fontSize * 1.3);
  return {
    x: x - padX,
    y: y - padY,
    width: Math.max(40, Math.round(maxUnits * fontSize) + padX * 2),
    height: Math.max(lineHeight, lines.length * lineHeight + padY * 2),
  };
}

export function getAnnotationBounds(ann: Annotation): RectBounds {
  switch (ann.kind) {
    case "arrow":
    case "line": {
      const x = Math.min(ann.x1, ann.x2);
      const y = Math.min(ann.y1, ann.y2);
      return {
        x,
        y,
        width: Math.max(8, Math.abs(ann.x2 - ann.x1)),
        height: Math.max(8, Math.abs(ann.y2 - ann.y1)),
      };
    }
    case "rect":
    case "ellipse":
    case "mosaic":
    case "blur":
      return { x: ann.x, y: ann.y, width: ann.width, height: ann.height };
    case "pen":
    case "highlighter": {
      if (ann.points.length === 0) {
        return { x: 0, y: 0, width: 0, height: 0 };
      }
      let minX = Infinity;
      let minY = Infinity;
      let maxX = -Infinity;
      let maxY = -Infinity;
      for (const pt of ann.points) {
        if (pt.x < minX) minX = pt.x;
        if (pt.y < minY) minY = pt.y;
        if (pt.x > maxX) maxX = pt.x;
        if (pt.y > maxY) maxY = pt.y;
      }
      const pad = Math.max(4, ann.strokeWidth / 2);
      return {
        x: minX - pad,
        y: minY - pad,
        width: Math.max(8, maxX - minX + pad * 2),
        height: Math.max(8, maxY - minY + pad * 2),
      };
    }
    case "text":
      return estimateTextBounds(ann.text, ann.x, ann.y, ann.fontSize);
    case "counter":
      return {
        x: ann.x - ann.radius,
        y: ann.y - ann.radius,
        width: ann.radius * 2,
        height: ann.radius * 2,
      };
  }
}

function hitTestPolyline(points: readonly Point[], px: number, py: number, threshold: number): boolean {
  if (points.length === 0) return false;
  if (points.length === 1) {
    return Math.hypot(px - points[0].x, py - points[0].y) <= threshold;
  }
  for (let i = 1; i < points.length; i += 1) {
    if (distanceToSegment(px, py, points[i - 1].x, points[i - 1].y, points[i].x, points[i].y) <= threshold) {
      return true;
    }
  }
  return false;
}

export function isPointInAnnotation(ann: Annotation, px: number, py: number): boolean {
  const tolerance = 10;
  switch (ann.kind) {
    case "arrow":
    case "line":
      return distanceToSegment(px, py, ann.x1, ann.y1, ann.x2, ann.y2) <= Math.max(tolerance, ann.strokeWidth + 4);
    case "pen":
    case "highlighter":
      return hitTestPolyline(ann.points, px, py, Math.max(tolerance, ann.strokeWidth * 0.8));
    case "counter":
      return Math.hypot(px - ann.x, py - ann.y) <= ann.radius + 4;
    case "rect":
    case "ellipse":
    case "mosaic":
    case "blur":
    case "text": {
      const b = getAnnotationBounds(ann);
      return px >= b.x - 4 && px <= b.x + b.width + 4 && py >= b.y - 4 && py <= b.y + b.height + 4;
    }
  }
}

export function hitTestAnnotation(annotations: readonly Annotation[], px: number, py: number): Annotation | null {
  for (let i = annotations.length - 1; i >= 0; i -= 1) {
    if (isPointInAnnotation(annotations[i], px, py)) {
      return annotations[i];
    }
  }
  return null;
}

export function moveAnnotation(ann: Annotation, dx: number, dy: number): Annotation {
  switch (ann.kind) {
    case "arrow":
    case "line":
      return { ...ann, x1: ann.x1 + dx, y1: ann.y1 + dy, x2: ann.x2 + dx, y2: ann.y2 + dy };
    case "rect":
    case "ellipse":
    case "mosaic":
    case "blur":
    case "text":
    case "counter":
      return { ...ann, x: ann.x + dx, y: ann.y + dy };
    case "pen":
    case "highlighter":
      return { ...ann, points: ann.points.map((pt) => ({ x: pt.x + dx, y: pt.y + dy })) };
  }
}

export function resizeBoxByHandle(
  origin: RectBounds,
  handle: ResizeHandle,
  cursorX: number,
  cursorY: number,
): RectBounds {
  let left = origin.x;
  let top = origin.y;
  let right = origin.x + origin.width;
  let bottom = origin.y + origin.height;

  if (handle.includes("w")) left = cursorX;
  if (handle.includes("e")) right = cursorX;
  if (handle.includes("n")) top = cursorY;
  if (handle.includes("s")) bottom = cursorY;

  return {
    x: Math.min(left, right),
    y: Math.min(top, bottom),
    width: Math.max(8, Math.abs(right - left)),
    height: Math.max(8, Math.abs(bottom - top)),
  };
}

export function resizeAnnotation(
  origin: Annotation,
  handle: ResizeHandle,
  cursorX: number,
  cursorY: number,
): Annotation {
  switch (origin.kind) {
    case "rect":
    case "ellipse":
    case "mosaic":
    case "blur": {
      const next = resizeBoxByHandle(
        { x: origin.x, y: origin.y, width: origin.width, height: origin.height },
        handle,
        cursorX,
        cursorY,
      );
      return { ...origin, ...next };
    }
    case "arrow":
    case "line": {
      if (handle === "nw" || handle === "w" || handle === "n") {
        return { ...origin, x1: cursorX, y1: cursorY };
      }
      return { ...origin, x2: cursorX, y2: cursorY };
    }
    case "counter": {
      const dist = Math.hypot(cursorX - origin.x, cursorY - origin.y);
      return { ...origin, radius: Math.round(Math.min(Math.max(dist, 12), 64)) };
    }
    case "text": {
      const bounds = getAnnotationBounds(origin);
      const next = resizeBoxByHandle(bounds, handle, cursorX, cursorY);
      const scale = next.height / Math.max(1, bounds.height);
      const nextSize = Math.round(Math.min(Math.max(origin.fontSize * scale, 12), 140));
      return { ...origin, fontSize: nextSize };
    }
    case "pen":
    case "highlighter": {
      const oldBounds = getAnnotationBounds(origin);
      const nextBounds = resizeBoxByHandle(oldBounds, handle, cursorX, cursorY);
      const scaleX = nextBounds.width / Math.max(1, oldBounds.width);
      const scaleY = nextBounds.height / Math.max(1, oldBounds.height);
      return {
        ...origin,
        points: origin.points.map((pt) => ({
          x: nextBounds.x + (pt.x - oldBounds.x) * scaleX,
          y: nextBounds.y + (pt.y - oldBounds.y) * scaleY,
        })),
      };
    }
  }
}

export function nextCounterNumber(annotations: readonly Annotation[]): number {
  const maxNumber = annotations.reduce((acc, cur) => {
    if (cur.kind !== "counter") return acc;
    return Math.max(acc, cur.number);
  }, 0);
  return maxNumber + 1;
}

export function rgbToRgbString(r: number, g: number, b: number): string {
  return `rgb(${Math.round(r)}, ${Math.round(g)}, ${Math.round(b)})`;
}
