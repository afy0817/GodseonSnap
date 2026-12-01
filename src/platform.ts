import type { AppInfo } from "./types.ts";

export function formatPlatformLabel(info: Pick<AppInfo, "os" | "displayServer">): string {
  if (info.os === "linux") {
    return `linux (${info.displayServer})`;
  }
  return info.os;
}
