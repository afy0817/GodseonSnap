import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import {
  formatElapsedTime,
  formatFileSize,
  formatRecordingFormatLabel,
} from "../recordingFormat";
import {
  advanceToastTimer,
  createToastTimerState,
  onToastHoverEnter,
  onToastHoverLeave,
  RECORDING_TOAST_DURATION_MS,
  type ToastTimerState,
} from "../recordingToastTimer";
import type { RecordingFinishedPayload } from "../types";
import { useWindowMessages } from "../useLocale";
import { CheckCircleIcon, CloseIcon, CopyIcon, FolderIcon } from "./Icons";

export default function RecordingToast() {
  const t = useWindowMessages();
  const [payload, setPayload] = useState<RecordingFinishedPayload | null>(null);
  const [paused, setPaused] = useState(false);

  const cardRef = useRef<HTMLDivElement | null>(null);
  const progressFillRef = useRef<HTMLDivElement | null>(null);
  const timerStateRef = useRef<ToastTimerState>(
    createToastTimerState(RECORDING_TOAST_DURATION_MS, false),
  );
  const closingRef = useRef(false);
  const actionPendingRef = useRef(false);

  const syncProgressBar = useCallback((ratio: number) => {
    const bar = progressFillRef.current;
    if (!bar) return;
    bar.style.transform = `scaleX(${ratio})`;
  }, []);

  const closeToast = useCallback(() => {
    if (closingRef.current) return;
    closingRef.current = true;
    void invoke("close_recording_toast");
  }, []);

  const runActionAndClose = useCallback(
    async (action: () => Promise<unknown>) => {
      if (closingRef.current || actionPendingRef.current) return;
      actionPendingRef.current = true;
      try {
        await action();
        closeToast();
      } finally {
        actionPendingRef.current = false;
      }
    },
    [closeToast],
  );

  const handleHoverEnter = useCallback(() => {
    timerStateRef.current = onToastHoverEnter(timerStateRef.current);
    setPaused(true);
    syncProgressBar(1);
  }, [syncProgressBar]);

  const handleHoverLeave = useCallback(() => {
    timerStateRef.current = onToastHoverLeave(timerStateRef.current);
    setPaused(false);
    syncProgressBar(1);
  }, [syncProgressBar]);

  useEffect(() => {
    void invoke<RecordingFinishedPayload | null>("get_last_recording_result").then((last) => {
      if (last) {
        closingRef.current = false;
        timerStateRef.current = createToastTimerState(RECORDING_TOAST_DURATION_MS, false);
        setPayload(last);
      }
    });
    const unlistenPromise = listen<RecordingFinishedPayload>("recording-finished", (event) => {
      closingRef.current = false;
      const isHovered = cardRef.current?.matches(":hover") ?? false;
      timerStateRef.current = createToastTimerState(RECORDING_TOAST_DURATION_MS, isHovered);
      setPaused(isHovered);
      syncProgressBar(1);
      setPayload(event.payload);
    });
    return () => {
      void unlistenPromise.then((unlisten) => unlisten());
    };
  }, [syncProgressBar]);

  useEffect(() => {
    if (!payload) return;

    const initiallyHovered = cardRef.current?.matches(":hover") ?? false;
    timerStateRef.current = createToastTimerState(RECORDING_TOAST_DURATION_MS, initiallyHovered);
    setPaused(initiallyHovered);
    syncProgressBar(1);

    let rafId: number | null = null;
    let prevNow = performance.now();

    const step = (now: number) => {
      const delta = Math.max(0, now - prevNow);
      prevNow = now;
      const tick = advanceToastTimer(timerStateRef.current, delta);
      timerStateRef.current = tick.state;
      syncProgressBar(tick.remainingRatio);
      if (tick.shouldClose && !actionPendingRef.current) {
        closeToast();
        return;
      }
      rafId = requestAnimationFrame(step);
    };

    rafId = requestAnimationFrame(step);
    return () => {
      if (rafId !== null) {
        cancelAnimationFrame(rafId);
      }
    };
  }, [closeToast, payload, syncProgressBar]);

  if (!payload) {
    return (
      <div className="floating-window-stage">
        <div className="record-toast">
          <span className="toast-meta">{t.toast.loading}</span>
        </div>
      </div>
    );
  }

  const fileName = payload.path.split(/[\\/]/).pop() ?? payload.path;

  return (
    <div className="floating-window-stage">
      <div
        ref={cardRef}
        className="record-toast"
        onMouseEnter={handleHoverEnter}
        onMouseLeave={handleHoverLeave}
      >
        <div className="toast-header">
          <span className="toast-title">
            <CheckCircleIcon size={14} className="toast-ok-icon" />
            <strong>{t.toast.savedTitle}</strong>
            <span className="launcher-pill">{formatRecordingFormatLabel(payload.format)}</span>
          </span>
          <button
            type="button"
            className="icon-btn"
            aria-label={t.toast.close}
            onClick={closeToast}
          >
            <CloseIcon size={12} />
          </button>
        </div>
        <div className="toast-meta" title={payload.path}>
          {fileName} · {formatElapsedTime(payload.durationMs)} · {formatFileSize(payload.fileSizeBytes)}
        </div>
        <div className="toast-actions">
          <button
            type="button"
            className="chip-btn primary"
            onClick={() => void runActionAndClose(() => revealItemInDir(payload.path))}
          >
            <FolderIcon size={13} />
            <span>{t.toast.openFolder}</span>
          </button>
          <button
            type="button"
            className="chip-btn"
            onClick={() =>
              void runActionAndClose(() =>
                invoke("copy_text_to_clipboard", { text: payload.path }),
              )
            }
          >
            <CopyIcon size={13} />
            <span>{t.toast.copyPath}</span>
          </button>
        </div>
        <div className="toast-progress-track" aria-hidden="true">
          <div
            ref={progressFillRef}
            className={paused ? "toast-progress-fill paused" : "toast-progress-fill"}
          />
        </div>
      </div>
    </div>
  );
}
