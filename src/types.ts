export type DisplayServer = "macos" | "windows" | "x11" | "wayland" | "unknown";

export interface AppInfo {
  name: string;
  version: string;
  os: string;
  displayServer: DisplayServer;
  screenCapturePermission: boolean;
  systemLocale: string;
  managedByStore: boolean;
}

export type LanguagePreference = "auto" | "ko" | "en";
export type ImageFormatSetting = "png" | "jpeg" | "webp";
export type RecordingFormat = "mp4" | "mp4_h265" | "gif" | "webm";
export type AudioMode = "none" | "system" | "mic" | "both";

export interface ShortcutConfig {
  region: string;
  window: string;
  fullscreen: string;
  delayed: string;
  lastRegion: string;
  recordRegion: string;
  recordFullscreen: string;
  recordWindow: string;
  recordStop: string;
}

export interface SavedRegion {
  monitorId: number;
  pixelX: number;
  pixelY: number;
  pixelWidth: number;
  pixelHeight: number;
}

export interface Settings {
  copyAfterCapture: boolean;
  saveAfterCapture: boolean;
  openEditorAfterCapture: boolean;
  includeWindowShadow: boolean;
  delaySeconds: number;
  shortcuts: ShortcutConfig;
  lastRegion: SavedRegion | null;
  defaultSaveDir: string | null;
  filenameTemplate: string;
  defaultSaveFormat: ImageFormatSetting;
  jpegQuality: number;
  saveSequence: number;
  ffmpegPath: string | null;
  recordingFormat: RecordingFormat;
  recordingFps: number;
  recordingGifFps: number;
  recordingAudioMode: AudioMode;
  recordingMicDevice: string | null;
  recordingShowCursor: boolean;
  language: LanguagePreference;
  checkUpdatesOnStart: boolean;
  skippedUpdateVersion: string | null;
}

export interface PinMetadata {
  id: number;
  title: string;
  width: number;
  height: number;
}

export interface ShortcutError {
  action: string;
  accelerator: string;
  message: string;
}

export interface ShortcutStatus {
  supported: boolean;
  reason: string | null;
  registered: string[];
  errors: ShortcutError[];
}

export interface SettingsUpdateResult {
  settings: Settings;
  shortcutStatus: ShortcutStatus;
}

export type OverlayMode = "region" | "window" | "record_region" | "record_window";
export type FullscreenScope = "current_monitor" | "all_monitors";
export type DelayedTarget = "region" | "window" | "current_monitor" | "all_monitors";

export interface FfmpegCapabilities {
  h264Encoder: string | null;
  h265Encoder: string | null;
  webmEncoder: string | null;
  hasAac: boolean;
  hasOpus: boolean;
}

export interface FfmpegStatus {
  found: boolean;
  path: string | null;
  version: string | null;
  capabilities: FfmpegCapabilities;
  searched: string[];
  problem: string | null;
}

export interface AudioInputDevice {
  id: string;
  name: string;
  isDefault: boolean;
}

export interface RecordingStatusSnapshot {
  active: boolean;
  paused: boolean;
  muted: boolean;
  elapsedMs: number;
  format: RecordingFormat;
  audioMode: AudioMode;
  targetLabel: string;
}

export interface RecordingFinishedPayload {
  path: string;
  format: RecordingFormat;
  durationMs: number;
  fileSizeBytes: number;
}

export interface QrMatch {
  content: string;
  isUrl: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface OcrLineResult {
  text: string;
  score: number;
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface OcrOutputResult {
  text: string;
  lines: OcrLineResult[];
}

export interface MonitorSnapshotMeta {
  id: number;
  name: string;
  logicalX: number;
  logicalY: number;
  logicalWidth: number;
  logicalHeight: number;
  physicalX: number;
  physicalY: number;
  pixelWidth: number;
  pixelHeight: number;
  scaleFactor: number;
  isPrimary: boolean;
}

export interface PreparedDragFiles {
  filePath: string;
  iconPath: string;
}

export interface WindowOverlayRect {
  id: number;
  title: string;
  appName: string;
  pixelX: number;
  pixelY: number;
  pixelWidth: number;
  pixelHeight: number;
}

export interface OverlayBootstrap {
  sessionId: number;
  mode: OverlayMode;
  monitor: MonitorSnapshotMeta;
  windows: WindowOverlayRect[];
  includeWindowShadow: boolean;
}

export interface CaptureMetadata {
  id: number;
  width: number;
  height: number;
  mode: string;
  sourceName: string;
  capturedAtMs: number;
  savedPath: string | null;
}

export interface CountdownState {
  remaining: number;
  total: number;
  target: DelayedTarget;
}
