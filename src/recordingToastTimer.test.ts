import assert from "node:assert/strict";
import test from "node:test";
import {
  advanceToastTimer,
  createToastTimerState,
  onToastHoverEnter,
  onToastHoverLeave,
  RECORDING_TOAST_DURATION_MS,
  remainingToastRatio,
} from "./recordingToastTimer.ts";

test("recording toast counts down 5 seconds and triggers close at 0", () => {
  let state = createToastTimerState(RECORDING_TOAST_DURATION_MS, false);
  assert.equal(remainingToastRatio(state), 1);

  const half = advanceToastTimer(state, 2500);
  state = half.state;
  assert.equal(half.shouldClose, false);
  assert.equal(half.remainingRatio, 0.5);

  const end = advanceToastTimer(state, 2500);
  assert.equal(end.shouldClose, true);
  assert.equal(end.remainingRatio, 0);
});

test("hovering resets progress bar to full and pauses countdown until pointer leaves", () => {
  let state = createToastTimerState(RECORDING_TOAST_DURATION_MS, false);
  state = advanceToastTimer(state, 3500).state;
  assert.ok(remainingToastRatio(state) < 0.5);

  state = onToastHoverEnter(state);
  assert.equal(state.hovered, true);
  assert.equal(state.elapsedMs, 0);
  assert.equal(remainingToastRatio(state), 1);

  const whileHovered = advanceToastTimer(state, 12000);
  state = whileHovered.state;
  assert.equal(whileHovered.shouldClose, false);
  assert.equal(whileHovered.remainingRatio, 1);

  state = onToastHoverLeave(state);
  assert.equal(state.hovered, false);
  assert.equal(state.elapsedMs, 0);

  const after4s = advanceToastTimer(state, 4000);
  assert.equal(after4s.shouldClose, false);
  assert.ok(Math.abs(after4s.remainingRatio - 0.2) < 1e-6);

  const after5s = advanceToastTimer(after4s.state, 1000);
  assert.equal(after5s.shouldClose, true);
  assert.equal(after5s.remainingRatio, 0);
});
