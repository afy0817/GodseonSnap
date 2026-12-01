export type ToolType =
  | "select"
  | "arrow"
  | "line"
  | "rect"
  | "ellipse"
  | "pen"
  | "highlighter"
  | "text"
  | "counter"
  | "mosaic"
  | "blur"
  | "crop"
  | "eyedropper"
  | "ocrRegion";

export interface Point {
  x: number;
  y: number;
}

export interface RectBounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface ArrowAnnotation {
  id: string;
  kind: "arrow";
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  color: string;
  strokeWidth: number;
}

export interface LineAnnotation {
  id: string;
  kind: "line";
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  color: string;
  strokeWidth: number;
}

export interface RectAnnotation {
  id: string;
  kind: "rect";
  x: number;
  y: number;
  width: number;
  height: number;
  color: string;
  strokeWidth: number;
}

export interface EllipseAnnotation {
  id: string;
  kind: "ellipse";
  x: number;
  y: number;
  width: number;
  height: number;
  color: string;
  strokeWidth: number;
}

export interface PenAnnotation {
  id: string;
  kind: "pen";
  points: Point[];
  color: string;
  strokeWidth: number;
}

export interface HighlighterAnnotation {
  id: string;
  kind: "highlighter";
  points: Point[];
  color: string;
  strokeWidth: number;
}

export interface TextAnnotation {
  id: string;
  kind: "text";
  x: number;
  y: number;
  text: string;
  color: string;
  fontSize: number;
  strokeColor: string;
  strokeWidth: number;
  backgroundColor: string;
}

export interface CounterAnnotation {
  id: string;
  kind: "counter";
  x: number;
  y: number;
  number: number;
  color: string;
  radius: number;
}

export interface MosaicAnnotation {
  id: string;
  kind: "mosaic";
  x: number;
  y: number;
  width: number;
  height: number;
  blockSize: number;
}

export interface BlurAnnotation {
  id: string;
  kind: "blur";
  x: number;
  y: number;
  width: number;
  height: number;
  radius: number;
}

export type Annotation =
  | ArrowAnnotation
  | LineAnnotation
  | RectAnnotation
  | EllipseAnnotation
  | PenAnnotation
  | HighlighterAnnotation
  | TextAnnotation
  | CounterAnnotation
  | MosaicAnnotation
  | BlurAnnotation;

export interface ToolStyle {
  color: string;
  strokeWidth: number;
  fontSize: number;
  textStrokeColor: string;
  textStrokeWidth: number;
  textBgColor: string;
  mosaicBlockSize: number;
  blurRadius: number;
}

export const DEFAULT_TOOL_STYLE: ToolStyle = {
  color: "#ff4757",
  strokeWidth: 4,
  fontSize: 28,
  textStrokeColor: "#111317",
  textStrokeWidth: 2,
  textBgColor: "transparent",
  mosaicBlockSize: 14,
  blurRadius: 10,
};

export const KOREAN_FONT_STACK =
  '"Apple SD Gothic Neo", "Malgun Gothic", "Noto Sans KR", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
