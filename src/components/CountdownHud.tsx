import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { CountdownState } from "../types";
import { useWindowMessages } from "../useLocale";

export default function CountdownHud() {
  const t = useWindowMessages();
  const [state, setState] = useState<CountdownState | null>(null);

  useEffect(() => {
    void invoke<CountdownState | null>("get_countdown_state").then((initial) => {
      if (initial) {
        setState(initial);
      }
    });
    const unlistenPromise = listen<CountdownState>("capture-countdown", (event) => {
      setState(event.payload);
    });

    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        void invoke("cancel_delayed_capture");
      }
    }
    window.addEventListener("keydown", onKeyDown);

    return () => {
      window.removeEventListener("keydown", onKeyDown);
      void unlistenPromise.then((unlisten) => unlisten());
    };
  }, []);

  return (
    <div className="floating-window-stage">
      <div className="countdown-hud">
        <div key={state?.remaining ?? "wait"} className="countdown-value">
          {state?.remaining ?? "..."}
        </div>
        <div className="countdown-info">
          <span>{t.countdown.waiting}</span>
          <button type="button" onClick={() => void invoke("cancel_delayed_capture")}>
            {t.countdown.cancelEsc}
          </button>
        </div>
      </div>
    </div>
  );
}
