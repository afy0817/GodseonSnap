import type { RecordingFormat } from "./types.ts";

export function formatRecordingFormatLabel(format: RecordingFormat): string {
  switch (format) {
    case "mp4":
      return "MP4";
    case "mp4_h265":
      return "MP4 H.265";
    case "gif":
      return "GIF";
    case "webm":
      return "WEBM";
  }
}

export function formatElapsedTime(elapsedMs: number): string {
  const totalSec = Math.max(0, Math.floor(elapsedMs / 1000));
  const hours = Math.floor(totalSec / 3600);
  const minutes = Math.floor((totalSec % 3600) / 60);
  const seconds = totalSec % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  if (hours > 0) {
    return `${pad(hours)}:${pad(minutes)}:${pad(seconds)}`;
  }
  return `${pad(minutes)}:${pad(seconds)}`;
}

export function formatFileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}
