export const RECORDING_TOAST_DURATION_MS = 5000;

export interface ToastTimerState {
  durationMs: number;
  elapsedMs: number;
  hovered: boolean;
}

export interface ToastTimerTick {
  state: ToastTimerState;
  remainingRatio: number;
  shouldClose: boolean;
}

export function createToastTimerState(
  durationMs: number = RECORDING_TOAST_DURATION_MS,
  hovered = false,
): ToastTimerState {
  return {
    durationMs: Math.max(1, durationMs),
    elapsedMs: 0,
    hovered,
  };
}

export function remainingToastRatio(state: ToastTimerState): number {
  if (state.hovered) return 1;
  const ratio = 1 - state.elapsedMs / state.durationMs;
  if (ratio <= 0) return 0;
  if (ratio >= 1) return 1;
  return ratio;
}

export function onToastHoverEnter(state: ToastTimerState): ToastTimerState {
  return {
    ...state,
    elapsedMs: 0,
    hovered: true,
  };
}

export function onToastHoverLeave(state: ToastTimerState): ToastTimerState {
  return {
    ...state,
    elapsedMs: 0,
    hovered: false,
  };
}

export function advanceToastTimer(state: ToastTimerState, deltaMs: number): ToastTimerTick {
  if (state.hovered) {
    const resetState: ToastTimerState = { ...state, elapsedMs: 0 };
    return {
      state: resetState,
      remainingRatio: 1,
      shouldClose: false,
    };
  }
  const safeDelta = Number.isFinite(deltaMs) && deltaMs > 0 ? deltaMs : 0;
  const elapsedMs = Math.min(state.durationMs, state.elapsedMs + safeDelta);
  const nextState: ToastTimerState = { ...state, elapsedMs };
  return {
    state: nextState,
    remainingRatio: remainingToastRatio(nextState),
    shouldClose: elapsedMs >= state.durationMs,
  };
}
