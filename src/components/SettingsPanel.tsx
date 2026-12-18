import { useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { UiMessages } from "../i18n";
import { CloseIcon } from "./Icons";
import { formatAcceleratorFromKeyInput } from "../overlayMath";
import type {
  AudioInputDevice,
  AudioMode,
  FfmpegStatus,
  ImageFormatSetting,
  LanguagePreference,
  Settings,
  ShortcutConfig,
  ShortcutStatus,
} from "../types";
import {
  downloadUrlForOs,
  isNewerVersion,
  type UpdateCheckState,
} from "../updateView";

interface SettingsPanelProps {
  t: UiMessages;
  currentVersion: string;
  os: string | undefined;
  managedByStore: boolean;
  settings: Settings;
  autostartEnabled: boolean;
  updateCheck: UpdateCheckState;
  shortcutStatus: ShortcutStatus | null;
  ffmpegStatus: FfmpegStatus | null;
  audioDevices: AudioInputDevice[];
  saving: boolean;
  onToggleAutostart: (enabled: boolean) => Promise<void>;
  onCheckUpdateNow: () => void;
  onSkipUpdateVersion: (version: string | null) => Promise<void>;
  onSave: (next: Settings) => Promise<void>;
  onClose: () => void;
}

const SHORTCUT_KEYS: (keyof ShortcutConfig)[] = [
  "region",
  "window",
  "fullscreen",
  "delayed",
  "lastRegion",
  "recordRegion",
  "recordFullscreen",
  "recordWindow",
  "recordStop",
];

export default function SettingsPanel({
  t,
  currentVersion,
  os,
  managedByStore,
  settings,
  autostartEnabled,
  updateCheck,
  shortcutStatus,
  ffmpegStatus,
  audioDevices,
  saving,
  onToggleAutostart,
  onCheckUpdateNow,
  onSkipUpdateVersion,
  onSave,
  onClose,
}: SettingsPanelProps) {
  const [draft, setDraft] = useState<Settings>(settings);
  const s = t.settings;

  const handleShortcutKeyDown = (
    field: keyof ShortcutConfig,
    event: ReactKeyboardEvent<HTMLInputElement>,
  ) => {
    event.preventDefault();
    if (event.key === "Backspace" || event.key === "Delete") {
      setDraft((prev) => ({
        ...prev,
        shortcuts: { ...prev.shortcuts, [field]: "" },
      }));
      return;
    }
    const accelerator = formatAcceleratorFromKeyInput(
      {
        key: event.key,
        code: event.code,
        ctrlKey: event.ctrlKey,
        metaKey: event.metaKey,
        altKey: event.altKey,
        shiftKey: event.shiftKey,
      },
      os,
    );
    if (!accelerator) return;
    setDraft((prev) => ({
      ...prev,
      shortcuts: { ...prev.shortcuts, [field]: accelerator },
    }));
  };

  const handleShortcutKeyUp = (
    field: keyof ShortcutConfig,
    event: ReactKeyboardEvent<HTMLInputElement>,
  ) => {
    if (event.code !== "PrintScreen" && event.key !== "PrintScreen") {
      return;
    }
    event.preventDefault();
    const accelerator = formatAcceleratorFromKeyInput(
      {
        key: event.key,
        code: event.code,
        ctrlKey: event.ctrlKey,
        metaKey: event.metaKey,
        altKey: event.altKey,
        shiftKey: event.shiftKey,
      },
      os,
    );
    if (!accelerator) return;
    setDraft((prev) => ({
      ...prev,
      shortcuts: { ...prev.shortcuts, [field]: accelerator },
    }));
  };

  const handlePickSaveDir = async () => {
    const selected = await open({ directory: true, multiple: false });
    if (typeof selected === "string" && selected.trim().length > 0) {
      setDraft((prev) => ({ ...prev, defaultSaveDir: selected }));
    }
  };

  const handlePickFfmpeg = async () => {
    const selected = await open({ directory: false, multiple: false });
    if (typeof selected === "string" && selected.trim().length > 0) {
      setDraft((prev) => ({ ...prev, ffmpegPath: selected }));
    }
  };

  const foundRelease =
    updateCheck.state === "done" &&
    updateCheck.release &&
    isNewerVersion(updateCheck.release.version, currentVersion)
      ? updateCheck.release
      : null;
  const isSkippedRelease = Boolean(
    foundRelease && settings.skippedUpdateVersion === foundRelease.version,
  );

  const updateSummaryText = (() => {
    switch (updateCheck.state) {
      case "idle":
        return s.notChecked;
      case "checking":
        return s.checking;
      case "failed":
        return s.updateFailed(updateCheck.detail);
      case "done":
        if (foundRelease) {
          const base = s.updateAvailable(foundRelease.version);
          return isSkippedRelease ? `${base} (${s.skippedTag})` : base;
        }
        return s.latestVersion(currentVersion);
    }
  })();

  return (
    <aside className="settings-panel">
      <div className="panel-header">
        <h2>{s.title}</h2>
        <button type="button" className="icon-btn" title={s.close} aria-label={s.close} onClick={onClose}>
          <CloseIcon size={14} />
        </button>
      </div>

      <div className="panel-section">
        <div className="section-title">{s.sectionGeneral}</div>
        <div className="stack-field">
          <span>{s.languageLabel}</span>
          <div className="segmented">
            {(
              [
                ["auto", s.langAuto],
                ["ko", s.langKo],
                ["en", s.langEn],
              ] as [LanguagePreference, string][]
            ).map(([lang, label]) => (
              <button
                key={lang}
                type="button"
                className={draft.language === lang ? "active" : ""}
                onClick={() => setDraft((prev) => ({ ...prev, language: lang }))}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        <label className="check-row">
          <input
            type="checkbox"
            checked={autostartEnabled}
            onChange={(event) => void onToggleAutostart(event.target.checked)}
          />
          {s.autostart}
        </label>
        <div className="notice">{s.autostartHint}</div>
        <div className="notice">{s.trayResidentHint}</div>
      </div>

      {!managedByStore && (
        <div className="panel-section">
          <div className="section-title">{s.sectionUpdate}</div>
          <div className="update-summary-row">
            <span>{s.currentVersion(currentVersion)}</span>
            <button
              type="button"
              disabled={updateCheck.state === "checking"}
              onClick={onCheckUpdateNow}
            >
              {updateCheck.state === "checking" ? s.checking : s.checkNow}
            </button>
          </div>
          <div className="notice">{updateSummaryText}</div>
          {foundRelease && (
            <div className="folder-row">
              <button
                type="button"
                className="primary"
                onClick={() => void openUrl(downloadUrlForOs(foundRelease, os))}
              >
                {s.download}
              </button>
              <button type="button" onClick={() => void openUrl(foundRelease.page)}>
                {s.releaseNotes}
              </button>
              <button
                type="button"
                onClick={() =>
                  void onSkipUpdateVersion(isSkippedRelease ? null : foundRelease.version)
                }
              >
                {isSkippedRelease ? s.unskipVersion : s.skipVersion}
              </button>
            </div>
          )}
          <label className="check-row">
            <input
              type="checkbox"
              checked={draft.checkUpdatesOnStart}
              onChange={(event) =>
                setDraft((prev) => ({ ...prev, checkUpdatesOnStart: event.target.checked }))
              }
            />
            {s.checkOnStart}
          </label>
        </div>
      )}

      <div className="panel-section">
        <div className="section-title">{s.sectionRecording}</div>
        <div className="notice">
          {ffmpegStatus?.found
            ? s.ffmpegFound(ffmpegStatus.version ?? "", ffmpegStatus.path ?? "")
            : s.ffmpegMissing}
        </div>
        {!ffmpegStatus?.found && (
          <div className="folder-row">
            <button type="button" onClick={() => void openUrl("https://ffmpeg.org/download.html")}>
              {s.ffmpegDownloadPage}
            </button>
          </div>
        )}
        <div className="folder-row">
          <input
            type="text"
            value={draft.ffmpegPath ?? ""}
            placeholder={s.ffmpegPlaceholder}
            onChange={(event) =>
              setDraft((prev) => ({
                ...prev,
                ffmpegPath: event.target.value.trim() ? event.target.value : null,
              }))
            }
          />
          <button type="button" onClick={() => void handlePickFfmpeg()}>
            {s.browse}
          </button>
        </div>

        <div className="delay-row">
          <span>{s.recordFormat}</span>
          <div className="segmented">
            {(["mp4", "gif", "webm"] as const).map((container) => {
              const isMp4Selected =
                draft.recordingFormat === "mp4" || draft.recordingFormat === "mp4_h265";
              const isActive =
                container === "mp4" ? isMp4Selected : draft.recordingFormat === container;
              return (
                <button
                  key={container}
                  type="button"
                  className={isActive ? "active" : ""}
                  onClick={() =>
                    setDraft((prev) => {
                      if (container === "mp4") {
                        const alreadyMp4 =
                          prev.recordingFormat === "mp4" || prev.recordingFormat === "mp4_h265";
                        return alreadyMp4 ? prev : { ...prev, recordingFormat: "mp4" };
                      }
                      return { ...prev, recordingFormat: container };
                    })
                  }
                >
                  {container.toUpperCase()}
                </button>
              );
            })}
          </div>
        </div>

        {(draft.recordingFormat === "mp4" || draft.recordingFormat === "mp4_h265") && (
          <>
            <div className="delay-row">
              <span>{s.mp4Codec}</span>
              <div className="segmented">
                <button
                  type="button"
                  className={draft.recordingFormat === "mp4" ? "active" : ""}
                  onClick={() => setDraft((prev) => ({ ...prev, recordingFormat: "mp4" }))}
                >
                  H.264
                </button>
                <button
                  type="button"
                  className={draft.recordingFormat === "mp4_h265" ? "active" : ""}
                  disabled={Boolean(
                    ffmpegStatus?.found &&
                      !ffmpegStatus.capabilities.h265Encoder &&
                      draft.ffmpegPath === settings.ffmpegPath,
                  )}
                  onClick={() => setDraft((prev) => ({ ...prev, recordingFormat: "mp4_h265" }))}
                >
                  H.265
                </button>
              </div>
            </div>
            {draft.recordingFormat === "mp4_h265" && ffmpegStatus?.found && (
              <div className="notice">
                {ffmpegStatus.capabilities.h265Encoder
                  ? s.h265EncoderHint(ffmpegStatus.capabilities.h265Encoder)
                  : s.h265Unavailable}
              </div>
            )}
          </>
        )}

        <div className="delay-row">
          <span>{draft.recordingFormat === "gif" ? s.gifFps : s.videoFps}</span>
          <div className="segmented">
            {(draft.recordingFormat === "gif" ? [10, 15] : [30, 60]).map((fps) => {
              const currentFps =
                draft.recordingFormat === "gif" ? draft.recordingGifFps : draft.recordingFps;
              return (
                <button
                  key={fps}
                  type="button"
                  className={currentFps === fps ? "active" : ""}
                  onClick={() =>
                    setDraft((prev) =>
                      prev.recordingFormat === "gif"
                        ? { ...prev, recordingGifFps: fps }
                        : { ...prev, recordingFps: fps },
                    )
                  }
                >
                  {fps}fps
                </button>
              );
            })}
          </div>
        </div>

        <label className="stack-field">
          <span>{s.audioMode}</span>
          <select
            value={draft.recordingAudioMode}
            onChange={(event) =>
              setDraft((prev) => ({
                ...prev,
                recordingAudioMode: event.target.value as AudioMode,
              }))
            }
          >
            <option value="none">{s.audioNone}</option>
            <option value="system">{s.audioSystem}</option>
            <option value="mic">{s.audioMic}</option>
            <option value="both">{s.audioBoth}</option>
          </select>
        </label>

        {(draft.recordingAudioMode === "mic" || draft.recordingAudioMode === "both") && (
          <label className="stack-field">
            <span>{s.micDevice}</span>
            <select
              value={draft.recordingMicDevice ?? ""}
              onChange={(event) =>
                setDraft((prev) => ({
                  ...prev,
                  recordingMicDevice: event.target.value || null,
                }))
              }
            >
              <option value="">{s.defaultMic}</option>
              {audioDevices.map((dev) => (
                <option key={dev.id} value={dev.id}>
                  {dev.name}
                </option>
              ))}
            </select>
          </label>
        )}

        <label className="check-row">
          <input
            type="checkbox"
            checked={draft.recordingShowCursor}
            onChange={(event) =>
              setDraft((prev) => ({ ...prev, recordingShowCursor: event.target.checked }))
            }
          />
          {s.showCursor}
        </label>
      </div>

      <div className="panel-section">
        <div className="section-title">{s.sectionSave}</div>
        <div className="folder-row">
          <input
            type="text"
            readOnly
            value={draft.defaultSaveDir ?? s.defaultFolderHint}
            title={draft.defaultSaveDir ?? s.defaultFolderHint}
          />
          <button type="button" onClick={() => void handlePickSaveDir()}>
            {s.chooseFolder}
          </button>
        </div>
        <label className="stack-field">
          <span>{s.filenameTemplate}</span>
          <input
            type="text"
            value={draft.filenameTemplate}
            onChange={(event) =>
              setDraft((prev) => ({ ...prev, filenameTemplate: event.target.value }))
            }
          />
        </label>
        <div className="delay-row">
          <span>{s.stillFormat}</span>
          <div className="segmented">
            {(["png", "jpeg", "webp"] as ImageFormatSetting[]).map((fmt) => (
              <button
                key={fmt}
                type="button"
                className={draft.defaultSaveFormat === fmt ? "active" : ""}
                onClick={() => setDraft((prev) => ({ ...prev, defaultSaveFormat: fmt }))}
              >
                {fmt.toUpperCase()}
              </button>
            ))}
          </div>
        </div>
        {draft.defaultSaveFormat === "jpeg" && (
          <label className="delay-row">
            <span>{s.jpegQuality(draft.jpegQuality)}</span>
            <input
              type="range"
              min={50}
              max={100}
              value={draft.jpegQuality}
              onChange={(event) =>
                setDraft((prev) => ({ ...prev, jpegQuality: Number(event.target.value) }))
              }
            />
          </label>
        )}
      </div>

      <div className="panel-section">
        <div className="section-title">{s.sectionCapture}</div>
        <div className="stack-field">
          <span>{s.afterCaptureLabel}</span>
          <label className="check-row">
            <input
              type="checkbox"
              checked={draft.copyAfterCapture}
              onChange={(event) =>
                setDraft((prev) => ({ ...prev, copyAfterCapture: event.target.checked }))
              }
            />
            {s.copyAfterCapture}
          </label>
          <label className="check-row">
            <input
              type="checkbox"
              checked={draft.saveAfterCapture}
              onChange={(event) =>
                setDraft((prev) => ({ ...prev, saveAfterCapture: event.target.checked }))
              }
            />
            {s.saveAfterCapture}
          </label>
          {draft.saveAfterCapture && (
            <div className="notice">
              {s.saveAfterCaptureHint(draft.defaultSaveDir ?? s.defaultFolderHint)}
            </div>
          )}
          <label className="check-row">
            <input
              type="checkbox"
              checked={draft.openEditorAfterCapture}
              onChange={(event) =>
                setDraft((prev) => ({ ...prev, openEditorAfterCapture: event.target.checked }))
              }
            />
            {s.openEditorAfterCapture}
          </label>
        </div>
        <label className="check-row">
          <input
            type="checkbox"
            checked={draft.includeWindowShadow}
            onChange={(event) =>
              setDraft((prev) => ({ ...prev, includeWindowShadow: event.target.checked }))
            }
          />
          {s.includeShadow}
        </label>
        <div className="delay-row">
          <span>{s.defaultDelay}</span>
          <div className="segmented">
            {[3, 5, 10].map((sec) => (
              <button
                key={sec}
                type="button"
                className={draft.delaySeconds === sec ? "active" : ""}
                onClick={() => setDraft((prev) => ({ ...prev, delaySeconds: sec }))}
              >
                {t.subbar.seconds(sec)}
              </button>
            ))}
          </div>
        </div>
      </div>

      <div className="panel-section">
        <div className="section-title">{s.sectionShortcuts}</div>
        {shortcutStatus && !shortcutStatus.supported && shortcutStatus.reason && (
          <p className="notice">{shortcutStatus.reason}</p>
        )}
        <div className="shortcut-list">
          {SHORTCUT_KEYS.map((key) => (
            <label key={key} className="shortcut-row">
              <span>{t.shortcuts[key]}</span>
              <input
                type="text"
                readOnly
                value={draft.shortcuts[key]}
                placeholder={s.shortcutPlaceholder}
                onKeyDown={(event) => handleShortcutKeyDown(key, event)}
                onKeyUp={(event) => handleShortcutKeyUp(key, event)}
              />
            </label>
          ))}
        </div>
        {shortcutStatus && shortcutStatus.errors.length > 0 && (
          <ul className="shortcut-errors">
            {shortcutStatus.errors.map((err) => (
              <li key={`${err.action}-${err.accelerator}`}>
                {err.action} ({err.accelerator}): {err.message}
              </li>
            ))}
          </ul>
        )}
      </div>

      <div className="panel-footer">
        <button
          type="button"
          className="primary"
          disabled={saving}
          onClick={() => void onSave(draft)}
        >
          {saving ? s.saving : s.save}
        </button>
      </div>
    </aside>
  );
}
