import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { openUrl } from "@tauri-apps/plugin-opener";
import CaptureOverlay from "./components/CaptureOverlay";
import CountdownHud from "./components/CountdownHud";
import EditorCanvas from "./components/EditorCanvas";
import {
  AllMonitorsIcon,
  BrandMarkIcon,
  ClipboardIcon,
  HomeIcon,
  MonitorIcon,
  RecordDotIcon,
  RegionIcon,
  RepeatIcon,
  SettingsIcon,
  TimerIcon,
  WindowCaptureIcon,
} from "./components/Icons";
import PinWindow from "./components/PinWindow";
import RecordingBorder from "./components/RecordingBorder";
import RecordingToast from "./components/RecordingToast";
import SettingsPanel from "./components/SettingsPanel";
import { MESSAGES, resolveLocale } from "./i18n";
import { formatPlatformLabel } from "./platform";
import { formatRecordingFormatLabel } from "./recordingFormat";
import type {
  AppInfo,
  AudioInputDevice,
  CaptureMetadata,
  DelayedTarget,
  FfmpegStatus,
  FullscreenScope,
  OverlayMode,
  RecordingFinishedPayload,
  Settings,
  SettingsUpdateResult,
  ShortcutStatus,
} from "./types";
import {
  downloadUrlForOs,
  fetchLatestRelease,
  pendingUpdateRelease,
  type UpdateCheckState,
} from "./updateView";

function parsePrefixedId(label: string, prefix: string): number | null {
  if (!label.startsWith(prefix)) return null;
  const parsed = Number.parseInt(label.slice(prefix.length), 10);
  return Number.isNaN(parsed) ? null : parsed;
}

function formatShortcutBadge(accelerator: string | undefined, os: string | undefined, fallback: string): string {
  if (!accelerator) return fallback;
  if (os !== "macos") return accelerator;
  return accelerator
    .split("+")
    .map((part) => {
      switch (part.trim().toLowerCase()) {
        case "command":
        case "cmd":
        case "commandorcontrol":
        case "super":
          return "⌘";
        case "shift":
          return "⇧";
        case "option":
        case "alt":
          return "⌥";
        case "control":
        case "ctrl":
          return "⌃";
        default:
          return part.trim().toUpperCase();
      }
    })
    .join("");
}

export default function App() {
  const windowLabel = getCurrentWindow().label;
  const isTransparentWindow =
    windowLabel === "record-border" ||
    windowLabel === "record-toast" ||
    windowLabel === "countdown" ||
    windowLabel.startsWith("pin-");

  useLayoutEffect(() => {
    document.documentElement.classList.toggle("transparent-window", isTransparentWindow);
    return () => {
      document.documentElement.classList.remove("transparent-window");
    };
  }, [isTransparentWindow]);

  const overlayMonitorId = parsePrefixedId(windowLabel, "overlay-");
  if (overlayMonitorId !== null) {
    return <CaptureOverlay monitorId={overlayMonitorId} />;
  }
  const pinId = parsePrefixedId(windowLabel, "pin-");
  if (pinId !== null) {
    return <PinWindow pinId={pinId} />;
  }
  if (windowLabel === "countdown") {
    return <CountdownHud />;
  }
  if (windowLabel === "record-border") {
    return <RecordingBorder />;
  }
  if (windowLabel === "record-toast") {
    return <RecordingToast />;
  }
  return <MainShell />;
}

function MainShell() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [autostartEnabled, setAutostartEnabled] = useState(false);
  const [shortcutStatus, setShortcutStatus] = useState<ShortcutStatus | null>(null);
  const [ffmpegStatus, setFfmpegStatus] = useState<FfmpegStatus | null>(null);
  const [audioDevices, setAudioDevices] = useState<AudioInputDevice[]>([]);
  const [updateCheck, setUpdateCheck] = useState<UpdateCheckState>({ state: "idle" });
  const [updateNoticeDismissed, setUpdateNoticeDismissed] = useState(false);
  const [captureMeta, setCaptureMeta] = useState<CaptureMetadata | null>(null);
  const [captureBuffer, setCaptureBuffer] = useState<ArrayBuffer | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [savingSettings, setSavingSettings] = useState(false);
  const [delaySeconds, setDelaySeconds] = useState<number>(3);
  const [delayTarget, setDelayTarget] = useState<DelayedTarget>("region");
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const checkingUpdateRef = useRef(false);

  const locale = useMemo(
    () => resolveLocale(settings?.language ?? "auto", info?.systemLocale ?? navigator.language),
    [info?.systemLocale, settings?.language],
  );
  const t = MESSAGES[locale];

  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  const runUpdateCheck = useCallback(async () => {
    if (checkingUpdateRef.current) return;
    checkingUpdateRef.current = true;
    setUpdateCheck({ state: "checking" });
    try {
      const release = await fetchLatestRelease();
      setUpdateCheck({ state: "done", release, at: Date.now() });
      setUpdateNoticeDismissed(false);
    } catch (err: unknown) {
      const detail =
        err instanceof Error ? (err.name === "AbortError" ? "timeout" : err.message) : String(err);
      setUpdateCheck({ state: "failed", detail, at: Date.now() });
    } finally {
      checkingUpdateRef.current = false;
    }
  }, []);

  const loadLatestImage = useCallback(async (meta: CaptureMetadata) => {
    const buffer = await invoke<ArrayBuffer>("get_latest_capture_image");
    setCaptureBuffer(buffer);
    setCaptureMeta(meta);
    setErrorMessage(null);
  }, []);

  useEffect(() => {
    let cancelled = false;

    async function bootstrap() {
      const [appInfo, loadedSettings, status, latestMeta] = await Promise.all([
        invoke<AppInfo>("app_info"),
        invoke<Settings>("get_settings"),
        invoke<ShortcutStatus>("get_shortcut_status"),
        invoke<CaptureMetadata | null>("get_latest_capture_meta"),
      ]);
      if (cancelled) return;

      setInfo(appInfo);
      setSettings(loadedSettings);
      setDelaySeconds(loadedSettings.delaySeconds);
      setShortcutStatus(status);

      if (latestMeta) {
        void loadLatestImage(latestMeta);
      }
      if (loadedSettings.checkUpdatesOnStart) {
        void runUpdateCheck();
      }

      void invoke<FfmpegStatus>("get_ffmpeg_status")
        .then((ffStatus) => {
          if (!cancelled) setFfmpegStatus(ffStatus);
        })
        .catch(() => {});

      void invoke<AudioInputDevice[]>("list_audio_inputs")
        .then((devices) => {
          if (!cancelled) setAudioDevices(devices);
        })
        .catch(() => {});

      void invoke<boolean>("get_autostart_enabled")
        .then((autostart) => {
          if (!cancelled) setAutostartEnabled(autostart);
        })
        .catch(() => {});
    }

    bootstrap().catch((err: unknown) => {
      if (!cancelled) {
        setErrorMessage(err instanceof Error ? err.message : String(err));
      }
    });

    return () => {
      cancelled = true;
    };
  }, [loadLatestImage, runUpdateCheck]);

  useEffect(() => {
    const unlistenReady = listen<CaptureMetadata>("capture-ready", (event) => {
      void loadLatestImage(event.payload);
      void invoke<Settings>("get_settings").then((latestSettings) => {
        setSettings(latestSettings);
        setStatusMessage(
          event.payload.mode === "clipboard"
            ? t.banners.clipboardLoaded(event.payload.width, event.payload.height)
            : t.banners.captureDone(
                event.payload.width,
                event.payload.height,
                latestSettings.copyAfterCapture,
              ),
        );
      });
    });

    const unlistenCleared = listen("capture-cleared", () => {
      setCaptureMeta(null);
      setCaptureBuffer(null);
    });

    const unlistenError = listen<string>("capture-error", (event) => {
      setErrorMessage(event.payload);
    });

    const unlistenRecFinished = listen<RecordingFinishedPayload>("recording-finished", (event) => {
      setStatusMessage(t.banners.recordingSaved(event.payload.path));
    });

    const unlistenOpenSettings = listen("open-settings", () => {
      setSettingsOpen(true);
    });

    const unlistenPermissionMissing = listen("screen-capture-permission-missing", () => {
      setInfo((prev) => (prev ? { ...prev, screenCapturePermission: false } : prev));
    });

    return () => {
      void unlistenReady.then((unlisten) => unlisten());
      void unlistenCleared.then((unlisten) => unlisten());
      void unlistenError.then((unlisten) => unlisten());
      void unlistenRecFinished.then((unlisten) => unlisten());
      void unlistenOpenSettings.then((unlisten) => unlisten());
      void unlistenPermissionMissing.then((unlisten) => unlisten());
    };
  }, [loadLatestImage, t]);

  useEffect(() => {
    if (info?.os !== "macos" || info.screenCapturePermission) return;

    const refreshPermission = () => {
      void invoke<boolean>("check_screen_capture_permission")
        .then((granted) => {
          if (granted) {
            setInfo((prev) => (prev ? { ...prev, screenCapturePermission: true } : prev));
          }
        })
        .catch(() => {});
    };

    window.addEventListener("focus", refreshPermission);
    return () => {
      window.removeEventListener("focus", refreshPermission);
    };
  }, [info?.os, info?.screenCapturePermission]);

  const handleRequestScreenCapturePermission = async () => {
    try {
      const granted = await invoke<boolean>("request_screen_capture_permission", {
        openSettings: true,
      });
      if (granted) {
        setInfo((prev) => (prev ? { ...prev, screenCapturePermission: true } : prev));
      }
    } catch (err: unknown) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const runAction = async (fn: () => Promise<unknown>, successText?: string) => {
    setErrorMessage(null);
    setStatusMessage(null);
    try {
      await fn();
      if (successText) {
        setStatusMessage(successText);
      }
    } catch (err: unknown) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSaveSettings = async (next: Settings) => {
    setSavingSettings(true);
    setErrorMessage(null);
    try {
      const result = await invoke<SettingsUpdateResult>("update_settings", { settings: next });
      setSettings(result.settings);
      setDelaySeconds(result.settings.delaySeconds);
      setShortcutStatus(result.shortcutStatus);
      const refreshedFfmpeg = await invoke<FfmpegStatus>("get_ffmpeg_status");
      setFfmpegStatus(refreshedFfmpeg);
      const nextLocale = resolveLocale(
        result.settings.language,
        info?.systemLocale ?? navigator.language,
      );
      setStatusMessage(MESSAGES[nextLocale].banners.settingsSaved);
    } catch (err: unknown) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    } finally {
      setSavingSettings(false);
    }
  };

  const handleToggleAutostart = async (enabled: boolean) => {
    try {
      const actual = await invoke<boolean>("set_autostart_enabled", { enabled });
      setAutostartEnabled(actual);
    } catch (err: unknown) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSkipUpdateVersion = async (version: string | null) => {
    if (!settings) return;
    await handleSaveSettings({ ...settings, skippedUpdateVersion: version });
  };

  const handleEditorNotify = useCallback((msg: string) => {
    setErrorMessage(null);
    setStatusMessage(msg);
  }, []);

  const handleEditorError = useCallback((err: string) => {
    setStatusMessage(null);
    setErrorMessage(err);
  }, []);

  const pendingUpdate = info
    ? pendingUpdateRelease(updateCheck, info.version, settings?.skippedUpdateVersion ?? null)
    : null;

  const isEditing = Boolean(captureMeta && captureBuffer);
  const kbd = (acc: string | undefined) => formatShortcutBadge(acc, info?.os, t.banners.unassigned);

  return (
    <div className="shell">
      <header className="shell-header">
        <div className="brand">
          <span className="brand-mark">
            <BrandMarkIcon size={15} />
          </span>
          <h1>GodseonSnap</h1>
          {info && (
            <span className="badge">
              v{info.version} · {formatPlatformLabel(info)}
            </span>
          )}
        </div>

        <div className="header-actions">
          {isEditing && (
            <>
              <button
                type="button"
                className="chip-btn"
                onClick={() =>
                  void runAction(() => invoke("start_overlay_capture", { mode: "region" as OverlayMode }))
                }
              >
                <RegionIcon size={13} />
                <span>{t.header.region}</span>
              </button>
              <button
                type="button"
                className="chip-btn"
                onClick={() =>
                  void runAction(() => invoke("start_overlay_capture", { mode: "window" as OverlayMode }))
                }
              >
                <WindowCaptureIcon size={13} />
                <span>{t.header.window}</span>
              </button>
              <button
                type="button"
                className="chip-btn"
                title={t.header.homeTitle}
                aria-label={t.header.homeAria}
                onClick={() => {
                  setCaptureMeta(null);
                  setCaptureBuffer(null);
                  setStatusMessage(null);
                }}
              >
                <HomeIcon size={13} />
                <span>{t.header.home}</span>
              </button>
            </>
          )}
          <button
            type="button"
            className="chip-btn"
            onClick={() => void runAction(() => invoke("load_clipboard_image"))}
          >
            <ClipboardIcon size={13} />
            <span>{t.header.clipboard}</span>
          </button>
          <button
            type="button"
            className={settingsOpen ? "chip-btn active" : "chip-btn"}
            onClick={() => setSettingsOpen((open) => !open)}
          >
            <SettingsIcon size={13} />
            <span>{t.header.settings}</span>
            {pendingUpdate && <span className="update-dot" />}
          </button>
        </div>
      </header>

      {info && info.os === "macos" && !info.screenCapturePermission && (
        <div className="banner warning permission-banner">
          <span>{t.banners.macosPermission}</span>
          <div className="permission-banner-actions">
            <button
              type="button"
              className="warning-action-btn"
              onClick={() => void handleRequestScreenCapturePermission()}
            >
              {t.banners.requestPermission}
            </button>
            <button
              type="button"
              className="warning-action-btn secondary"
              onClick={() => void invoke("relaunch_app")}
            >
              {t.banners.restartApp}
            </button>
          </div>
        </div>
      )}

      {info && info.displayServer === "wayland" && (
        <div className="banner info">{t.banners.waylandNotice}</div>
      )}

      {pendingUpdate && !updateNoticeDismissed && (
        <div className="banner update-banner">
          <span>{t.settings.updateAvailable(pendingUpdate.version)}</span>
          <div className="update-banner-actions">
            <button
              type="button"
              className="primary"
              onClick={() => void openUrl(downloadUrlForOs(pendingUpdate, info?.os))}
            >
              {t.settings.download}
            </button>
            <button type="button" onClick={() => void openUrl(pendingUpdate.page)}>
              {t.settings.releaseNotes}
            </button>
            <button
              type="button"
              onClick={() => {
                void handleSkipUpdateVersion(pendingUpdate.version);
                setUpdateNoticeDismissed(true);
              }}
            >
              {t.settings.skipVersion}
            </button>
            <button type="button" onClick={() => setUpdateNoticeDismissed(true)}>
              {t.settings.close}
            </button>
          </div>
        </div>
      )}

      {errorMessage && <div className="banner error">{errorMessage}</div>}
      {statusMessage && <div className="banner status">{statusMessage}</div>}

      <div className="workspace">
        <section className="canvas-stage">
          {captureMeta && captureBuffer ? (
            <EditorCanvas
              t={t}
              os={info?.os}
              captureMeta={captureMeta}
              imageBuffer={captureBuffer}
              settings={settings}
              onNotify={handleEditorNotify}
              onError={handleEditorError}
            />
          ) : (
            <div className="launcher-grid">
              <div className="launcher-card">
                <div className="launcher-card-head">
                  <span className="launcher-title">{t.header.captureSection}</span>
                  <span className="launcher-sub">{t.header.captureSectionSub}</span>
                </div>
                <div className="launcher-list">
                  <button
                    type="button"
                    className="launcher-item"
                    onClick={() =>
                      void runAction(() => invoke("start_overlay_capture", { mode: "region" as OverlayMode }))
                    }
                  >
                    <span className="launcher-item-left">
                      <RegionIcon size={15} />
                      <span>{t.shortcuts.region}</span>
                    </span>
                    <kbd className="kbd">{kbd(settings?.shortcuts.region)}</kbd>
                  </button>
                  <button
                    type="button"
                    className="launcher-item"
                    onClick={() =>
                      void runAction(() => invoke("start_overlay_capture", { mode: "window" as OverlayMode }))
                    }
                  >
                    <span className="launcher-item-left">
                      <WindowCaptureIcon size={15} />
                      <span>{t.shortcuts.window}</span>
                    </span>
                    <kbd className="kbd">{kbd(settings?.shortcuts.window)}</kbd>
                  </button>
                  <button
                    type="button"
                    className="launcher-item"
                    onClick={() =>
                      void runAction(() =>
                        invoke("capture_fullscreen", { scope: "current_monitor" as FullscreenScope }),
                      )
                    }
                  >
                    <span className="launcher-item-left">
                      <MonitorIcon size={15} />
                      <span>{t.shortcuts.fullscreen}</span>
                    </span>
                    <kbd className="kbd">{kbd(settings?.shortcuts.fullscreen)}</kbd>
                  </button>
                  <button
                    type="button"
                    className="launcher-item"
                    onClick={() =>
                      void runAction(() =>
                        invoke("capture_fullscreen", { scope: "all_monitors" as FullscreenScope }),
                      )
                    }
                  >
                    <span className="launcher-item-left">
                      <AllMonitorsIcon size={15} />
                      <span>{t.header.allMonitors}</span>
                    </span>
                  </button>
                  <button
                    type="button"
                    className="launcher-item"
                    disabled={!settings?.lastRegion}
                    onClick={() => void runAction(() => invoke("recapture_last_region"))}
                  >
                    <span className="launcher-item-left">
                      <RepeatIcon size={15} />
                      <span>{t.shortcuts.lastRegion}</span>
                    </span>
                    <kbd className="kbd">{kbd(settings?.shortcuts.lastRegion)}</kbd>
                  </button>
                  <button
                    type="button"
                    className="launcher-item"
                    onClick={() => void runAction(() => invoke("load_clipboard_image"))}
                  >
                    <span className="launcher-item-left">
                      <ClipboardIcon size={15} />
                      <span>{t.header.clipboard}</span>
                    </span>
                  </button>
                </div>
              </div>

              <div className="launcher-stack">
                <div className="launcher-card">
                  <div className="launcher-card-head">
                    <span className="launcher-title">{t.subbar.record}</span>
                    <span className="launcher-pill">
                      {formatRecordingFormatLabel(settings?.recordingFormat ?? "mp4")}
                    </span>
                  </div>
                  <div className="launcher-list">
                    <button
                      type="button"
                      className="launcher-item"
                      onClick={() =>
                        void runAction(() =>
                          invoke("start_overlay_capture", { mode: "record_region" as OverlayMode }),
                        )
                      }
                    >
                      <span className="launcher-item-left">
                        <RecordDotIcon size={15} className="rec-accent" />
                        <span>{t.shortcuts.recordRegion}</span>
                      </span>
                      <kbd className="kbd">{kbd(settings?.shortcuts.recordRegion)}</kbd>
                    </button>
                    <button
                      type="button"
                      className="launcher-item"
                      onClick={() =>
                        void runAction(() =>
                          invoke("start_recording", {
                            target: { kind: "fullscreen", monitorId: null },
                          }),
                        )
                      }
                    >
                      <span className="launcher-item-left">
                        <MonitorIcon size={15} />
                        <span>{t.shortcuts.recordFullscreen}</span>
                      </span>
                      <kbd className="kbd">{kbd(settings?.shortcuts.recordFullscreen)}</kbd>
                    </button>
                    <button
                      type="button"
                      className="launcher-item"
                      onClick={() =>
                        void runAction(() =>
                          invoke("start_overlay_capture", { mode: "record_window" as OverlayMode }),
                        )
                      }
                    >
                      <span className="launcher-item-left">
                        <WindowCaptureIcon size={15} />
                        <span>{t.shortcuts.recordWindow}</span>
                      </span>
                      <kbd className="kbd">{kbd(settings?.shortcuts.recordWindow)}</kbd>
                    </button>
                  </div>
                  <div className="launcher-card-foot">
                    <span>{t.shortcuts.recordStop}</span>
                    <kbd className="kbd">{kbd(settings?.shortcuts.recordStop)}</kbd>
                  </div>
                </div>

                <div className="launcher-card">
                  <div className="launcher-card-head">
                    <span className="launcher-title">
                      <TimerIcon size={13} />
                      <span>{t.shortcuts.delayed}</span>
                    </span>
                    <kbd className="kbd">{kbd(settings?.shortcuts.delayed)}</kbd>
                  </div>
                  <div className="timer-controls">
                    <select
                      value={delaySeconds}
                      onChange={(event) => setDelaySeconds(Number(event.target.value))}
                    >
                      <option value={3}>{t.subbar.seconds(3)}</option>
                      <option value={5}>{t.subbar.seconds(5)}</option>
                      <option value={10}>{t.subbar.seconds(10)}</option>
                    </select>
                    <select
                      value={delayTarget}
                      onChange={(event) => setDelayTarget(event.target.value as DelayedTarget)}
                    >
                      <option value="region">{t.subbar.targetRegion}</option>
                      <option value="window">{t.subbar.targetWindow}</option>
                      <option value="current_monitor">{t.subbar.targetCurrentMonitor}</option>
                      <option value="all_monitors">{t.subbar.targetAllMonitors}</option>
                    </select>
                    <button
                      type="button"
                      className="primary"
                      onClick={() =>
                        void runAction(() =>
                          invoke("start_delayed_capture", { seconds: delaySeconds, target: delayTarget }),
                        )
                      }
                    >
                      {t.subbar.startTimer}
                    </button>
                  </div>
                </div>
              </div>
            </div>
          )}
        </section>

        {settingsOpen && settings && (
          <SettingsPanel
            t={t}
            currentVersion={info?.version ?? "0.1.5"}
            os={info?.os}
            settings={settings}
            autostartEnabled={autostartEnabled}
            updateCheck={updateCheck}
            shortcutStatus={shortcutStatus}
            ffmpegStatus={ffmpegStatus}
            audioDevices={audioDevices}
            saving={savingSettings}
            onToggleAutostart={handleToggleAutostart}
            onCheckUpdateNow={() => void runUpdateCheck()}
            onSkipUpdateVersion={handleSkipUpdateVersion}
            onSave={handleSaveSettings}
            onClose={() => setSettingsOpen(false)}
          />
        )}
      </div>
    </div>
  );
}
