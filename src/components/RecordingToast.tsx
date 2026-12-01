import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import {
  formatElapsedTime,
  formatFileSize,
  formatRecordingFormatLabel,
} from "../recordingFormat";
import type { RecordingFinishedPayload } from "../types";
import { useWindowMessages } from "../useLocale";
import { CheckCircleIcon, CloseIcon, CopyIcon, FolderIcon } from "./Icons";

export default function RecordingToast() {
  const t = useWindowMessages();
  const [payload, setPayload] = useState<RecordingFinishedPayload | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    void invoke<RecordingFinishedPayload | null>("get_last_recording_result").then((last) => {
      if (last) setPayload(last);
    });
    const unlistenPromise = listen<RecordingFinishedPayload>("recording-finished", (event) => {
      setPayload(event.payload);
      setCopied(false);
    });
    return () => {
      void unlistenPromise.then((unlisten) => unlisten());
    };
  }, []);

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
      <div className="record-toast">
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
            onClick={() => void invoke("close_recording_toast")}
          >
            <CloseIcon size={12} />
          </button>
        </div>
        <div className="toast-meta" title={payload.path}>
          {fileName} · {formatElapsedTime(payload.durationMs)} · {formatFileSize(payload.fileSizeBytes)}
        </div>
        <div className="toast-actions">
          <button type="button" className="chip-btn primary" onClick={() => void revealItemInDir(payload.path)}>
            <FolderIcon size={13} />
            <span>{t.toast.openFolder}</span>
          </button>
          <button
            type="button"
            className="chip-btn"
            onClick={() =>
              void invoke("copy_text_to_clipboard", { text: payload.path }).then(() => setCopied(true))
            }
          >
            <CopyIcon size={13} />
            <span>{copied ? t.toast.copied : t.toast.copyPath}</span>
          </button>
        </div>
      </div>
    </div>
  );
}
