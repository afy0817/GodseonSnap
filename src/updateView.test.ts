import assert from "node:assert/strict";
import test from "node:test";
import {
  downloadUrlForOs,
  isNewerVersion,
  parseVersion,
  pendingUpdateRelease,
  releaseOf,
} from "./updateView.ts";

test("parseVersion and isNewerVersion compare semver and pre-releases", () => {
  assert.deepEqual(parseVersion("v1.2.3"), [1, 2, 3]);
  assert.deepEqual(parseVersion("0.2.0-beta.1"), [0, 2, 0]);
  assert.equal(parseVersion("invalid"), null);

  assert.equal(isNewerVersion("0.2.0", "0.1.0"), true);
  assert.equal(isNewerVersion("0.1.0", "0.1.0"), false);
  assert.equal(isNewerVersion("0.1.0", "0.1.0-beta.1"), true);
  assert.equal(isNewerVersion("0.1.0-beta.1", "0.1.0"), false);
});

test("releaseOf filters drafts and picks OS download URLs", () => {
  const draft = releaseOf({
    tag_name: "v0.2.0",
    html_url: "https://github.com/afy0817/GodseonSnap/releases/tag/v0.2.0",
    draft: true,
    assets: [],
  });
  assert.equal(draft, null);

  const parsed = releaseOf({
    tag_name: "v0.2.0",
    html_url: "https://github.com/afy0817/GodseonSnap/releases/tag/v0.2.0",
    published_at: "2026-12-01T00:00:00Z",
    draft: false,
    assets: [
      {
        name: "GodseonSnap-0.2.0-macos-arm64.dmg",
        browser_download_url:
          "https://github.com/afy0817/GodseonSnap/releases/download/v0.2.0/GodseonSnap-0.2.0-macos-arm64.dmg",
      },
      {
        name: "GodseonSnap-0.2.0-windows-setup.exe",
        browser_download_url:
          "https://github.com/afy0817/GodseonSnap/releases/download/v0.2.0/GodseonSnap-0.2.0-windows-setup.exe",
      },
    ],
  });
  assert.ok(parsed);
  assert.equal(parsed.version, "0.2.0");
  assert.equal(parsed.date, "2026-12-01");
  assert.ok(downloadUrlForOs(parsed, "macos").endsWith("-macos-arm64.dmg"));
  assert.ok(downloadUrlForOs(parsed, "windows").endsWith("-windows-setup.exe"));
  assert.equal(downloadUrlForOs(parsed, "linux"), parsed.page);

  const check = { state: "done" as const, release: parsed, at: Date.now() };
  assert.equal(pendingUpdateRelease(check, "0.1.0", null)?.version, "0.2.0");
  assert.equal(pendingUpdateRelease(check, "0.1.0", "0.2.0"), null);
});
