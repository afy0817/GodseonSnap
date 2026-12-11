import assert from "node:assert/strict";
import test from "node:test";
import {
  clampLoupeZoom,
  formatAcceleratorFromKeyInput,
  hitTestWindow,
  normalizeRect,
  nudgeRect,
  resizeRectByDelta,
  resizeRectFromHandle,
  rgbToHex,
  shouldShowOverlayToolbar,
} from "./overlayMath.ts";

test("normalizeRect supports reverse drag and square lock", () => {
  const normal = normalizeRect(200, 150, 100, 50, false, 1000, 800);
  assert.deepEqual(normal, { x: 100, y: 50, width: 100, height: 100 });

  const square = normalizeRect(100, 100, 180, 130, true, 1000, 800);
  assert.deepEqual(square, { x: 100, y: 100, width: 80, height: 80 });
});

test("nudgeRect and resizeRectByDelta respect 1px steps and monitor bounds", () => {
  const moved = nudgeRect({ x: 0, y: 5, width: 50, height: 40 }, -1, 1, 100, 100);
  assert.deepEqual(moved, { x: 0, y: 6, width: 50, height: 40 });

  const resized = resizeRectByDelta({ x: 80, y: 90, width: 20, height: 10 }, 5, -1, 100, 100);
  assert.deepEqual(resized, { x: 80, y: 90, width: 20, height: 9 });
});

test("resizeRectFromHandle resizes edges and corners cleanly", () => {
  const origin = { x: 100, y: 100, width: 200, height: 150 };
  const draggedEast = resizeRectFromHandle(origin, "e", 350, 200, false, 1000, 800);
  assert.deepEqual(draggedEast, { x: 100, y: 100, width: 250, height: 150 });

  const draggedCornerSquare = resizeRectFromHandle(origin, "se", 260, 180, true, 1000, 800);
  assert.deepEqual(draggedCornerSquare, { x: 100, y: 100, width: 160, height: 160 });
});

test("hitTestWindow returns topmost window matching point", () => {
  const windows = [
    { id: 1, title: "Top", appName: "AppA", pixelX: 50, pixelY: 50, pixelWidth: 200, pixelHeight: 200 },
    { id: 2, title: "Bottom", appName: "AppB", pixelX: 0, pixelY: 0, pixelWidth: 500, pixelHeight: 500 },
  ];
  assert.equal(hitTestWindow(windows, 100, 100)?.id, 1);
  assert.equal(hitTestWindow(windows, 10, 10)?.id, 2);
  assert.equal(hitTestWindow(windows, 900, 900), null);
});

test("clampLoupeZoom and rgbToHex format expected values", () => {
  assert.equal(clampLoupeZoom(2), 4);
  assert.equal(clampLoupeZoom(10.4), 10);
  assert.equal(clampLoupeZoom(32), 16);
  assert.equal(rgbToHex(76, 141, 255), "#4C8DFF");
});

test("shouldShowOverlayToolbar hides toolbar once rect selection starts", () => {
  assert.equal(shouldShowOverlayToolbar("region", null), true);
  assert.equal(shouldShowOverlayToolbar("record_region", null), true);
  assert.equal(shouldShowOverlayToolbar("region", { x: 10, y: 20, width: 0, height: 0 }), false);
  assert.equal(
    shouldShowOverlayToolbar("record_region", { x: 10, y: 20, width: 120, height: 80 }),
    false,
  );
  assert.equal(shouldShowOverlayToolbar("window", null), true);
  assert.equal(
    shouldShowOverlayToolbar("window", { x: 10, y: 20, width: 120, height: 80 }),
    true,
  );
  assert.equal(shouldShowOverlayToolbar("record_window", null), true);
});

test("formatAcceleratorFromKeyInput maps modifier + key combos", () => {
  assert.equal(
    formatAcceleratorFromKeyInput({
      key: "!",
      code: "Digit1",
      ctrlKey: false,
      metaKey: false,
      altKey: true,
      shiftKey: true,
    }),
    "Alt+Shift+1",
  );
  assert.equal(
    formatAcceleratorFromKeyInput({
      key: "Shift",
      code: "ShiftLeft",
      ctrlKey: false,
      metaKey: false,
      altKey: false,
      shiftKey: true,
    }),
    null,
  );
  assert.equal(
    formatAcceleratorFromKeyInput({
      key: "r",
      code: "KeyR",
      ctrlKey: false,
      metaKey: true,
      altKey: false,
      shiftKey: true,
    }),
    "CommandOrControl+Shift+R",
  );
  assert.equal(
    formatAcceleratorFromKeyInput(
      {
        key: "1",
        code: "Digit1",
        ctrlKey: false,
        metaKey: true,
        altKey: false,
        shiftKey: true,
      },
      "macos",
    ),
    "Command+Shift+1",
  );
  assert.equal(
    formatAcceleratorFromKeyInput(
      {
        key: "PrintScreen",
        code: "PrintScreen",
        ctrlKey: false,
        metaKey: false,
        altKey: false,
        shiftKey: false,
      },
      "windows",
    ),
    "PrintScreen",
  );
  assert.equal(
    formatAcceleratorFromKeyInput(
      {
        key: "F9",
        code: "F9",
        ctrlKey: false,
        metaKey: false,
        altKey: false,
        shiftKey: false,
      },
      "windows",
    ),
    "F9",
  );
  assert.equal(
    formatAcceleratorFromKeyInput(
      {
        key: "s",
        code: "KeyS",
        ctrlKey: false,
        metaKey: true,
        altKey: false,
        shiftKey: true,
      },
      "windows",
    ),
    "Super+Shift+S",
  );
  assert.equal(
    formatAcceleratorFromKeyInput(
      {
        key: "1",
        code: "Digit1",
        ctrlKey: true,
        metaKey: false,
        altKey: false,
        shiftKey: true,
      },
      "windows",
    ),
    "Ctrl+Shift+1",
  );
  assert.equal(
    formatAcceleratorFromKeyInput(
      {
        key: "a",
        code: "KeyA",
        ctrlKey: false,
        metaKey: false,
        altKey: false,
        shiftKey: false,
      },
      "windows",
    ),
    null,
  );
});
