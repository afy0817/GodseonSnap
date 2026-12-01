import { getAnnotationBounds } from "./geometry";
import { KOREAN_FONT_STACK, type Annotation, type RectBounds } from "./types";

function drawArrow(
  ctx: CanvasRenderingContext2D,
  x1: number,
  y1: number,
  x2: number,
  y2: number,
  color: string,
  strokeWidth: number,
): void {
  const angle = Math.atan2(y2 - y1, x2 - x1);
  const headLength = Math.max(12, strokeWidth * 3.6);
  const lineEndX = x2 - Math.cos(angle) * (headLength * 0.7);
  const lineEndY = y2 - Math.sin(angle) * (headLength * 0.7);

  ctx.save();
  ctx.strokeStyle = color;
  ctx.fillStyle = color;
  ctx.lineWidth = strokeWidth;
  ctx.lineCap = "round";
  ctx.beginPath();
  ctx.moveTo(x1, y1);
  ctx.lineTo(lineEndX, lineEndY);
  ctx.stroke();

  ctx.beginPath();
  ctx.moveTo(x2, y2);
  ctx.lineTo(x2 - headLength * Math.cos(angle - Math.PI / 6), y2 - headLength * Math.sin(angle - Math.PI / 6));
  ctx.lineTo(x2 - headLength * Math.cos(angle + Math.PI / 6), y2 - headLength * Math.sin(angle + Math.PI / 6));
  ctx.closePath();
  ctx.fill();
  ctx.restore();
}

function drawPolyline(
  ctx: CanvasRenderingContext2D,
  points: readonly { x: number; y: number }[],
  color: string,
  strokeWidth: number,
  alpha: number,
): void {
  if (points.length === 0) return;
  ctx.save();
  ctx.globalAlpha = alpha;
  ctx.strokeStyle = color;
  ctx.fillStyle = color;
  ctx.lineWidth = strokeWidth;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";

  if (points.length === 1) {
    ctx.beginPath();
    ctx.arc(points[0].x, points[0].y, strokeWidth / 2, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();
    return;
  }

  ctx.beginPath();
  ctx.moveTo(points[0].x, points[0].y);
  for (let i = 1; i < points.length; i += 1) {
    ctx.lineTo(points[i].x, points[i].y);
  }
  ctx.stroke();
  ctx.restore();
}

function drawMosaicRegion(
  ctx: CanvasRenderingContext2D,
  sourceCanvas: CanvasImageSource,
  sourceWidth: number,
  sourceHeight: number,
  x: number,
  y: number,
  width: number,
  height: number,
  blockSize: number,
): void {
  const sx = Math.max(0, Math.floor(x));
  const sy = Math.max(0, Math.floor(y));
  const sw = Math.min(sourceWidth - sx, Math.ceil(width));
  const sh = Math.min(sourceHeight - sy, Math.ceil(height));
  if (sw < 1 || sh < 1) return;

  const block = Math.max(4, Math.round(blockSize));
  const smallW = Math.max(1, Math.ceil(sw / block));
  const smallH = Math.max(1, Math.ceil(sh / block));

  const temp = document.createElement("canvas");
  temp.width = smallW;
  temp.height = smallH;
  const tempCtx = temp.getContext("2d");
  if (!tempCtx) return;

  tempCtx.imageSmoothingEnabled = true;
  tempCtx.drawImage(sourceCanvas, sx, sy, sw, sh, 0, 0, smallW, smallH);

  ctx.save();
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(temp, 0, 0, smallW, smallH, sx, sy, sw, sh);
  ctx.restore();
}

function drawBlurRegion(
  ctx: CanvasRenderingContext2D,
  sourceCanvas: CanvasImageSource,
  sourceWidth: number,
  sourceHeight: number,
  x: number,
  y: number,
  width: number,
  height: number,
  radius: number,
): void {
  const sx = Math.max(0, Math.floor(x));
  const sy = Math.max(0, Math.floor(y));
  const sw = Math.min(sourceWidth - sx, Math.ceil(width));
  const sh = Math.min(sourceHeight - sy, Math.ceil(height));
  if (sw < 1 || sh < 1) return;

  const blurPx = Math.max(1, radius);
  const pad = Math.ceil(blurPx * 2);
  const cropX = Math.max(0, sx - pad);
  const cropY = Math.max(0, sy - pad);
  const cropRight = Math.min(sourceWidth, sx + sw + pad);
  const cropBottom = Math.min(sourceHeight, sy + sh + pad);
  const cropW = cropRight - cropX;
  const cropH = cropBottom - cropY;

  const temp = document.createElement("canvas");
  temp.width = cropW;
  temp.height = cropH;
  const tempCtx = temp.getContext("2d");
  if (!tempCtx) return;

  tempCtx.filter = `blur(${blurPx}px)`;
  tempCtx.drawImage(sourceCanvas, cropX, cropY, cropW, cropH, 0, 0, cropW, cropH);

  ctx.save();
  ctx.beginPath();
  ctx.rect(sx, sy, sw, sh);
  ctx.clip();
  ctx.drawImage(temp, sx - cropX, sy - cropY, sw, sh, sx, sy, sw, sh);
  ctx.restore();
}

function drawAnnotation(
  ctx: CanvasRenderingContext2D,
  ann: Annotation,
  baseImage: CanvasImageSource,
  baseWidth: number,
  baseHeight: number,
): void {
  switch (ann.kind) {
    case "arrow":
      drawArrow(ctx, ann.x1, ann.y1, ann.x2, ann.y2, ann.color, ann.strokeWidth);
      return;
    case "line":
      ctx.save();
      ctx.strokeStyle = ann.color;
      ctx.lineWidth = ann.strokeWidth;
      ctx.lineCap = "round";
      ctx.beginPath();
      ctx.moveTo(ann.x1, ann.y1);
      ctx.lineTo(ann.x2, ann.y2);
      ctx.stroke();
      ctx.restore();
      return;
    case "rect":
      ctx.save();
      ctx.strokeStyle = ann.color;
      ctx.lineWidth = ann.strokeWidth;
      ctx.strokeRect(ann.x, ann.y, ann.width, ann.height);
      ctx.restore();
      return;
    case "ellipse":
      ctx.save();
      ctx.strokeStyle = ann.color;
      ctx.lineWidth = ann.strokeWidth;
      ctx.beginPath();
      ctx.ellipse(
        ann.x + ann.width / 2,
        ann.y + ann.height / 2,
        Math.abs(ann.width / 2),
        Math.abs(ann.height / 2),
        0,
        0,
        Math.PI * 2,
      );
      ctx.stroke();
      ctx.restore();
      return;
    case "pen":
      drawPolyline(ctx, ann.points, ann.color, ann.strokeWidth, 1);
      return;
    case "highlighter":
      drawPolyline(ctx, ann.points, ann.color, Math.max(14, ann.strokeWidth * 3), 0.36);
      return;
    case "mosaic":
      drawMosaicRegion(ctx, baseImage, baseWidth, baseHeight, ann.x, ann.y, ann.width, ann.height, ann.blockSize);
      return;
    case "blur":
      drawBlurRegion(ctx, baseImage, baseWidth, baseHeight, ann.x, ann.y, ann.width, ann.height, ann.radius);
      return;
    case "counter":
      ctx.save();
      ctx.beginPath();
      ctx.arc(ann.x, ann.y, ann.radius, 0, Math.PI * 2);
      ctx.fillStyle = ann.color;
      ctx.fill();
      ctx.lineWidth = 2.5;
      ctx.strokeStyle = "#ffffff";
      ctx.stroke();
      ctx.fillStyle = "#ffffff";
      ctx.font = `700 ${Math.round(ann.radius * 1.05)}px ${KOREAN_FONT_STACK}`;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(String(ann.number), ann.x, ann.y + 1);
      ctx.restore();
      return;
    case "text": {
      const lines = ann.text.split("\n");
      const lineHeight = Math.round(ann.fontSize * 1.3);
      ctx.save();
      ctx.font = `600 ${ann.fontSize}px ${KOREAN_FONT_STACK}`;
      ctx.textBaseline = "top";

      if (ann.backgroundColor !== "transparent") {
        const bounds = getAnnotationBounds(ann);
        ctx.fillStyle = ann.backgroundColor;
        ctx.fillRect(bounds.x, bounds.y, bounds.width, bounds.height);
      }

      lines.forEach((line, idx) => {
        const ly = ann.y + idx * lineHeight;
        if (ann.strokeWidth > 0 && ann.strokeColor !== "transparent") {
          ctx.strokeStyle = ann.strokeColor;
          ctx.lineWidth = ann.strokeWidth * 2;
          ctx.lineJoin = "round";
          ctx.strokeText(line, ann.x, ly);
        }
        ctx.fillStyle = ann.color;
        ctx.fillText(line, ann.x, ly);
      });
      ctx.restore();
    }
  }
}

export function renderComposedCanvas(
  baseImage: HTMLCanvasElement | ImageBitmap,
  annotations: readonly Annotation[],
): HTMLCanvasElement {
  const width = baseImage.width;
  const height = baseImage.height;
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d");
  if (!ctx) {
    throw new Error("Failed to acquire 2D context for export");
  }
  ctx.drawImage(baseImage, 0, 0);
  for (const ann of annotations) {
    drawAnnotation(ctx, ann, baseImage, width, height);
  }
  return canvas;
}

export function renderEditorView(
  ctx: CanvasRenderingContext2D,
  baseImage: HTMLCanvasElement | ImageBitmap,
  annotations: readonly Annotation[],
  draftAnnotation: Annotation | null,
  selectedId: string | null,
  cropRect: RectBounds | null,
): void {
  const width = baseImage.width;
  const height = baseImage.height;
  ctx.clearRect(0, 0, width, height);
  ctx.drawImage(baseImage, 0, 0);

  for (const ann of annotations) {
    drawAnnotation(ctx, ann, baseImage, width, height);
  }
  if (draftAnnotation) {
    drawAnnotation(ctx, draftAnnotation, baseImage, width, height);
  }

  if (selectedId) {
    const selected = annotations.find((item) => item.id === selectedId);
    if (selected) {
      const bounds = getAnnotationBounds(selected);
      ctx.save();
      ctx.strokeStyle = "#4c8dff";
      ctx.lineWidth = 2;
      ctx.setLineDash([6, 4]);
      ctx.strokeRect(bounds.x - 4, bounds.y - 4, bounds.width + 8, bounds.height + 8);
      ctx.restore();
    }
  }

  if (cropRect && cropRect.width > 0 && cropRect.height > 0) {
    ctx.save();
    ctx.fillStyle = "rgba(0, 0, 0, 0.5)";
    ctx.fillRect(0, 0, width, cropRect.y);
    ctx.fillRect(0, cropRect.y + cropRect.height, width, height - (cropRect.y + cropRect.height));
    ctx.fillRect(0, cropRect.y, cropRect.x, cropRect.height);
    ctx.fillRect(cropRect.x + cropRect.width, cropRect.y, width - (cropRect.x + cropRect.width), cropRect.height);
    ctx.strokeStyle = "#ffffff";
    ctx.lineWidth = 2;
    ctx.strokeRect(cropRect.x, cropRect.y, cropRect.width, cropRect.height);
    ctx.restore();
  }
}

export async function canvasToPngBytes(canvas: HTMLCanvasElement): Promise<Uint8Array> {
  const blob = await new Promise<Blob>((resolve, reject) => {
    canvas.toBlob((result) => {
      if (result) {
        resolve(result);
      } else {
        reject(new Error("Failed to encode canvas to PNG"));
      }
    }, "image/png");
  });
  const buffer = await blob.arrayBuffer();
  return new Uint8Array(buffer);
}

export function cropCanvas(source: HTMLCanvasElement, rect: RectBounds): HTMLCanvasElement {
  const x = Math.max(0, Math.round(rect.x));
  const y = Math.max(0, Math.round(rect.y));
  const w = Math.max(1, Math.min(source.width - x, Math.round(rect.width)));
  const h = Math.max(1, Math.min(source.height - y, Math.round(rect.height)));

  const out = document.createElement("canvas");
  out.width = w;
  out.height = h;
  const ctx = out.getContext("2d");
  if (!ctx) throw new Error("Failed to create crop canvas");
  ctx.drawImage(source, x, y, w, h, 0, 0, w, h);
  return out;
}

export function resizeCanvas(source: HTMLCanvasElement, targetWidth: number, targetHeight: number): HTMLCanvasElement {
  const w = Math.max(1, Math.round(targetWidth));
  const h = Math.max(1, Math.round(targetHeight));
  const out = document.createElement("canvas");
  out.width = w;
  out.height = h;
  const ctx = out.getContext("2d");
  if (!ctx) throw new Error("Failed to create resize canvas");
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(source, 0, 0, w, h);
  return out;
}

export function rotateCanvas90(source: HTMLCanvasElement, direction: "cw" | "ccw"): HTMLCanvasElement {
  const out = document.createElement("canvas");
  out.width = source.height;
  out.height = source.width;
  const ctx = out.getContext("2d");
  if (!ctx) throw new Error("Failed to create rotate canvas");
  ctx.translate(out.width / 2, out.height / 2);
  ctx.rotate(direction === "cw" ? Math.PI / 2 : -Math.PI / 2);
  ctx.drawImage(source, -source.width / 2, -source.height / 2);
  return out;
}

export function expandCanvas(
  source: HTMLCanvasElement,
  top: number,
  right: number,
  bottom: number,
  left: number,
  fillColor: string,
): HTMLCanvasElement {
  const padTop = Math.max(0, Math.round(top));
  const padRight = Math.max(0, Math.round(right));
  const padBottom = Math.max(0, Math.round(bottom));
  const padLeft = Math.max(0, Math.round(left));

  const out = document.createElement("canvas");
  out.width = source.width + padLeft + padRight;
  out.height = source.height + padTop + padBottom;
  const ctx = out.getContext("2d");
  if (!ctx) throw new Error("Failed to create expand canvas");
  if (fillColor !== "transparent") {
    ctx.fillStyle = fillColor;
    ctx.fillRect(0, 0, out.width, out.height);
  }
  ctx.drawImage(source, padLeft, padTop);
  return out;
}
