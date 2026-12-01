export const REPO = "afy0817/GodseonSnap";
export const LATEST_API = `https://api.github.com/repos/${REPO}/releases/latest`;

export interface ReleaseAsset {
  name: string;
  url: string;
}

export interface Release {
  version: string;
  tag: string;
  page: string;
  date: string | null;
  assets: ReleaseAsset[];
}

export type UpdateCheckState =
  | { state: "idle" }
  | { state: "checking" }
  | { state: "done"; release: Release | null; at: number }
  | { state: "failed"; detail: string; at: number };

export function parseVersion(raw: string): [number, number, number] | null {
  const match = /^v?(\d+)\.(\d+)\.(\d+)(?:[-+].*)?$/.exec(raw.trim());
  return match ? [Number(match[1]), Number(match[2]), Number(match[3])] : null;
}

function isPreRelease(raw: string): boolean {
  return /^v?\d+\.\d+\.\d+-/.test(raw.trim());
}

export function isNewerVersion(latest: string, current: string): boolean {
  const a = parseVersion(latest);
  const b = parseVersion(current);
  if (!a || !b) return false;
  for (let i = 0; i < 3; i += 1) {
    if (a[i] !== b[i]) {
      return a[i] > b[i];
    }
  }
  return !isPreRelease(latest) && isPreRelease(current);
}

export function releaseOf(json: unknown): Release | null {
  if (!json || typeof json !== "object") return null;
  const record = json as Record<string, unknown>;
  const tag = typeof record.tag_name === "string" ? record.tag_name : "";
  const page = typeof record.html_url === "string" ? record.html_url : "";
  if (!parseVersion(tag) || !page.startsWith("https://github.com/") || record.draft === true) {
    return null;
  }

  const assets = Array.isArray(record.assets)
    ? record.assets.flatMap((item): ReleaseAsset[] => {
        if (!item || typeof item !== "object") return [];
        const asset = item as Record<string, unknown>;
        const name = typeof asset.name === "string" ? asset.name : "";
        const url = typeof asset.browser_download_url === "string" ? asset.browser_download_url : "";
        return name && url.startsWith("https://github.com/") ? [{ name, url }] : [];
      })
    : [];

  const published = typeof record.published_at === "string" ? record.published_at.slice(0, 10) : "";
  return {
    version: tag.replace(/^v/, ""),
    tag,
    page,
    date: /^\d{4}-\d{2}-\d{2}$/.test(published) ? published : null,
    assets,
  };
}

export function downloadUrlForOs(release: Release, os: string | undefined): string {
  const suffixes =
    os === "macos"
      ? ["-macos-arm64.dmg", "-macos-universal.dmg"]
      : os === "windows"
        ? ["-windows-setup.exe"]
        : [];
  for (const suffix of suffixes) {
    const matched = release.assets.find((asset) => asset.name.endsWith(suffix));
    if (matched) return matched.url;
  }
  return release.page;
}

export function pendingUpdateRelease(
  check: UpdateCheckState,
  currentVersion: string,
  skippedVersion: string | null,
): Release | null {
  if (check.state !== "done" || !check.release) return null;
  const release = check.release;
  return isNewerVersion(release.version, currentVersion) && release.version !== skippedVersion
    ? release
    : null;
}

export async function fetchLatestRelease(): Promise<Release | null> {
  const controller = new AbortController();
  const timeoutId = setTimeout(() => controller.abort(), 15_000);
  try {
    const res = await fetch(LATEST_API, {
      headers: { Accept: "application/vnd.github+json" },
      cache: "no-store",
      signal: controller.signal,
    });
    if (res.status === 404) return null;
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    return releaseOf(await res.json());
  } finally {
    clearTimeout(timeoutId);
  }
}
