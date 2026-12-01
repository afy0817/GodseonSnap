import { invoke } from "@tauri-apps/api/core";

export function invokeBinary<T = void>(
  cmd: string,
  bytes: Uint8Array,
  meta?: Record<string, unknown>,
): Promise<T> {
  const headers = meta ? { "x-meta": encodeURIComponent(JSON.stringify(meta)) } : undefined;
  return invoke<T>(cmd, bytes, headers ? { headers } : undefined);
}
