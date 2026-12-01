import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import type { RecordingStatusSnapshot } from "../types";

export default function RecordingBorder() {
  const [paused, setPaused] = useState(false);

  useEffect(() => {
    const unlistenPromise = listen<RecordingStatusSnapshot>("recording-tick", (event) => {
      setPaused(event.payload.paused);
    });
    return () => {
      void unlistenPromise.then((unlisten) => unlisten());
    };
  }, []);

  return <div className={paused ? "record-border-frame paused" : "record-border-frame"} />;
}
