import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { openUrl } from "@tauri-apps/plugin-opener";
import AboutModal from "./components/AboutModal";
import CaptureOverlay from "./components/CaptureOverlay";
import CountdownHud from "./components/CountdownHud";
import EditorCanvas from "./components/EditorCanvas";
import {
  AllMonitorsIcon,
  BrandMarkIcon,
  ClipboardIcon,
  CloseIcon,
  HomeIcon,
  InfoIcon,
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

const STATUS_TOAST_DURATION_MS = 4000;

interface StatusToastState {
  id: number;
  text: string;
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
  const [permissionNoticeDismissed, setPermissionNoticeDismissed] = useState(false);
  const [waylandNoticeDismissed, setWaylandNoticeDismissed] = useState(false);
  const [captureMeta, setCaptureMeta] = useState<CaptureMetadata | null>(null);
  const [captureBuffer, setCaptureBuffer] = useState<ArrayBuffer | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [savingSettings, setSavingSettings] = useState(false);
  const [delaySeconds, setDelaySeconds] = useState<number>(3);
  const [delayTarget, setDelayTarget] = useState<DelayedTarget>("region");
  const [statusToast, setStatusToast] = useState<StatusToastState | null>(null);
  const [statusToastHovered, setStatusToastHovered] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const checkingUpdateRef = useRef(false);
  const statusToastSeqRef = useRef(0);

  const showStatusToast = useCallback((text: string) => {
    statusToastSeqRef.current += 1;
    setStatusToast({ id: statusToastSeqRef.current, text });
  }, []);

  const clearStatusToast = useCallback(() => {
    setStatusToast(null);
    setStatusToastHovered(false);
  }, []);

  useEffect(() => {
    if (!statusToast || statusToastHovered) return;
    const timer = window.setTimeout(() => {
      setStatusToast((current) => (current?.id === statusToast.id ? null : current));
    }, STATUS_TOAST_DURATION_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [statusToast, statusToastHovered]);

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
  }, []);

  useEffect(() => {
    let cancelled = false;

    async function bootstrap() {
      const [appInfo, loadedSettings, status, latestMeta, shouldOpenSettings] = await Promise.all([
        invoke<AppInfo>("app_info"),
        invoke<Settings>("get_settings"),
        invoke<ShortcutStatus>("get_shortcut_status"),
        invoke<CaptureMetadata | null>("get_latest_capture_meta"),
        invoke<boolean>("take_pending_open_settings"),
      ]);
      if (cancelled) return;

      setInfo(appInfo);
      setSettings(loadedSettings);
      setDelaySeconds(loadedSettings.delaySeconds);
      setShortcutStatus(status);
      if (shouldOpenSettings) {
        setSettingsOpen(true);
      }

      if (latestMeta) {
        void loadLatestImage(latestMeta);
      }
      if (loadedSettings.checkUpdatesOnStart && !appInfo.managedByStore) {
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
      setErrorMessage(null);
      void loadLatestImage(event.payload);
      void invoke<Settings>("get_settings").then((latestSettings) => {
        setSettings(latestSettings);
        showStatusToast(
          event.payload.mode === "clipboard"
            ? t.banners.clipboardLoaded(event.payload.width, event.payload.height)
            : t.banners.captureDone(
                event.payload.width,
                event.payload.height,
                latestSettings.copyAfterCapture,
                event.payload.savedPath,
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
      showStatusToast(t.banners.recordingSaved(event.payload.path));
    });

    const unlistenOpenSettings = listen("open-settings", () => {
      void invoke<boolean>("take_pending_open_settings").catch(() => {});
      setSettingsOpen(true);
    });

    const unlistenPermissionMissing = listen("screen-capture-permission-missing", () => {
      setPermissionNoticeDismissed(false);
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
  }, [loadLatestImage, showStatusToast, t]);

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
    clearStatusToast();
    try {
      await fn();
      if (successText) {
        showStatusToast(successText);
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
      showStatusToast(MESSAGES[nextLocale].banners.settingsSaved);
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
    showStatusToast(msg);
  }, [showStatusToast]);

  const handleEditorError = useCallback((err: string) => {
    clearStatusToast();
    setErrorMessage(err);
  }, [clearStatusToast]);

  const pendingUpdate =
    info && !info.managedByStore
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
          <h1>Godseon Snap</h1>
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
                  clearStatusToast();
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
          <button
            type="button"
            className={aboutOpen ? "chip-btn active" : "chip-btn"}
            onClick={() => setAboutOpen((open) => !open)}
          >
            <InfoIcon size={13} />
            <span>{t.header.about}</span>
          </button>
        </div>
      </header>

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
            currentVersion={info?.version ?? "0.1.8"}
            os={info?.os}
            managedByStore={info?.managedByStore ?? false}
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

      {aboutOpen && (
        <AboutModal
          t={t}
          version={info?.version ?? ""}
          onClose={() => setAboutOpen(false)}
          onError={handleEditorError}
        />
      )}

      <div className="app-toast-stack" role="region" aria-live="polite">
        {info && info.os === "macos" && !info.screenCapturePermission && !permissionNoticeDismissed && (
          <div className="app-toast warning" role="alert">
            <span className="app-toast-body">{t.banners.macosPermission}</span>
            <div className="app-toast-actions">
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
            <button
              type="button"
              className="app-toast-close"
              aria-label={t.toast.close}
              onClick={() => setPermissionNoticeDismissed(true)}
            >
              <CloseIcon size={12} />
            </button>
          </div>
        )}

        {info && info.displayServer === "wayland" && !waylandNoticeDismissed && (
          <div className="app-toast info" role="status">
            <span className="app-toast-body">{t.banners.waylandNotice}</span>
            <button
              type="button"
              className="app-toast-close"
              aria-label={t.toast.close}
              onClick={() => setWaylandNoticeDismissed(true)}
            >
              <CloseIcon size={12} />
            </button>
          </div>
        )}

        {pendingUpdate && !updateNoticeDismissed && (
          <div className="app-toast update" role="status">
            <span className="app-toast-body">{t.settings.updateAvailable(pendingUpdate.version)}</span>
            <div className="app-toast-actions">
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
            </div>
            <button
              type="button"
              className="app-toast-close"
              aria-label={t.settings.close}
              onClick={() => setUpdateNoticeDismissed(true)}
            >
              <CloseIcon size={12} />
            </button>
          </div>
        )}

        {errorMessage && (
          <div className="app-toast error" role="alert">
            <span className="app-toast-body">{errorMessage}</span>
            <button
              type="button"
              className="app-toast-close"
              aria-label={t.toast.close}
              onClick={() => setErrorMessage(null)}
            >
              <CloseIcon size={12} />
            </button>
          </div>
        )}

        {statusToast && (
          <div
            key={statusToast.id}
            className="app-toast status"
            role="status"
            onMouseEnter={() => setStatusToastHovered(true)}
            onMouseLeave={() => setStatusToastHovered(false)}
          >
            <span className="app-toast-body">{statusToast.text}</span>
            <button
              type="button"
              className="app-toast-close"
              aria-label={t.toast.close}
              onClick={clearStatusToast}
            >
              <CloseIcon size={12} />
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
