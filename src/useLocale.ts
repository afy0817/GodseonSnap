import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { MESSAGES, resolveLocale, type EffectiveLocale, type UiMessages } from "./i18n";
import type { AppInfo, LanguagePreference, Settings } from "./types";

export function useWindowMessages(): UiMessages {
  const [pref, setPref] = useState<LanguagePreference>("auto");
  const [systemLocale, setSystemLocale] = useState<string>(() => navigator.language);

  useEffect(() => {
    let cancelled = false;
    Promise.all([invoke<Settings>("get_settings"), invoke<AppInfo>("app_info")])
      .then(([settings, info]) => {
        if (cancelled) return;
        setPref(settings.language);
        setSystemLocale(info.systemLocale);
      })
      .catch(() => {});

    const unlistenPromise = listen<LanguagePreference>("language-changed", (event) => {
      setPref(event.payload);
    });

    return () => {
      cancelled = true;
      void unlistenPromise.then((unlisten) => unlisten());
    };
  }, []);

  const locale: EffectiveLocale = resolveLocale(pref, systemLocale);
  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  return MESSAGES[locale];
}
