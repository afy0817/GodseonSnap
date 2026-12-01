import assert from "node:assert/strict";
import test from "node:test";
import { formatPlatformLabel } from "./platform.ts";

test("formatPlatformLabel formats linux with display server", () => {
  assert.equal(formatPlatformLabel({ os: "linux", displayServer: "x11" }), "linux (x11)");
  assert.equal(formatPlatformLabel({ os: "linux", displayServer: "wayland" }), "linux (wayland)");
});

test("formatPlatformLabel returns os name on macOS and Windows", () => {
  assert.equal(formatPlatformLabel({ os: "macos", displayServer: "macos" }), "macos");
  assert.equal(formatPlatformLabel({ os: "windows", displayServer: "windows" }), "windows");
});
