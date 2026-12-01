import assert from "node:assert/strict";
import test from "node:test";
import {
  distanceToSegment,
  getAnnotationBounds,
  hitTestAnnotation,
  moveAnnotation,
  nextCounterNumber,
  resizeAnnotation,
  rgbToRgbString,
} from "./geometry.ts";
import type { Annotation } from "./types.ts";

test("distanceToSegment computes perpendicular and endpoint distances", () => {
  assert.equal(distanceToSegment(50, 10, 0, 0, 100, 0), 10);
  assert.equal(distanceToSegment(120, 0, 0, 0, 100, 0), 20);
});

test("hitTestAnnotation returns topmost matching annotation", () => {
  const items: Annotation[] = [
    { id: "r1", kind: "rect", x: 0, y: 0, width: 200, height: 200, color: "#f00", strokeWidth: 4 },
    { id: "c1", kind: "counter", x: 100, y: 100, number: 1, color: "#0f0", radius: 18 },
  ];
  assert.equal(hitTestAnnotation(items, 105, 102)?.id, "c1");
  assert.equal(hitTestAnnotation(items, 10, 10)?.id, "r1");
  assert.equal(hitTestAnnotation(items, 500, 500), null);
});

test("moveAnnotation and resizeAnnotation preserve annotation shape", () => {
  const rect: Annotation = {
    id: "r1",
    kind: "rect",
    x: 20,
    y: 30,
    width: 100,
    height: 60,
    color: "#fff",
    strokeWidth: 3,
  };
  const moved = moveAnnotation(rect, 15, -10);
  assert.deepEqual(getAnnotationBounds(moved), { x: 35, y: 20, width: 100, height: 60 });

  const resized = resizeAnnotation(rect, "se", 180, 140);
  assert.deepEqual(getAnnotationBounds(resized), { x: 20, y: 30, width: 160, height: 110 });
});

test("nextCounterNumber increments from highest existing counter", () => {
  const items: Annotation[] = [
    { id: "c1", kind: "counter", x: 10, y: 10, number: 1, color: "#f00", radius: 16 },
    { id: "c2", kind: "counter", x: 50, y: 50, number: 4, color: "#f00", radius: 16 },
  ];
  assert.equal(nextCounterNumber([]), 1);
  assert.equal(nextCounterNumber(items), 5);
  assert.equal(rgbToRgbString(12, 34, 56), "rgb(12, 34, 56)");
});
