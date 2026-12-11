import { useEffect } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { UiMessages } from "../i18n";
import { BrandMarkIcon, CloseIcon, GithubIcon } from "./Icons";

const REPO_URL = "https://github.com/afy0817/GodseonSnap";
const RELEASES_URL = `${REPO_URL}/releases`;
const ISSUES_URL = `${REPO_URL}/issues`;
const PRIVACY_URL = `${REPO_URL}/blob/main/PRIVACY.md`;

interface AboutModalProps {
  t: UiMessages;
  version: string;
  onClose: () => void;
  onError: (message: string) => void;
}

export default function AboutModal({ t, version, onClose, onError }: AboutModalProps) {
  const a = t.about;

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      onClose();
    }
    window.addEventListener("keydown", handleKeyDown, true);
    return () => window.removeEventListener("keydown", handleKeyDown, true);
  }, [onClose]);

  const openExternal = (url: string) => {
    void openUrl(url).catch((err: unknown) => {
      onError(err instanceof Error ? err.message : String(err));
    });
  };

  return (
    <div
      className="about-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <section
        className="about-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="about-modal-title"
      >
        <div className="about-head">
          <div className="about-head-top">
            <div className="about-title-row">
              <span className="brand-mark">
                <BrandMarkIcon size={15} />
              </span>
              <h2 id="about-modal-title">{a.title}</h2>
              {version && <span className="about-badge-ver">v{version}</span>}
              <span className="about-badge-lic">{a.licenseName}</span>
            </div>
            <button
              type="button"
              className="icon-btn"
              title={a.close}
              aria-label={a.close}
              onClick={onClose}
            >
              <CloseIcon size={14} />
            </button>
          </div>
          <p className="about-subtitle">{a.subtitle}</p>
        </div>

        <hr className="about-divider" />

        <dl className="about-dl">
          <dt>{a.developer}</dt>
          <dd>
            <strong>{a.developerName}</strong> <span className="about-handle">(@afy0817)</span>
          </dd>
          <dt>{a.copyright}</dt>
          <dd>{a.copyrightText}</dd>
          <dt>{a.license}</dt>
          <dd>{a.licenseName}</dd>
          <dt>{a.privacy}</dt>
          <dd>{a.privacyText}</dd>
        </dl>

        <hr className="about-divider" />

        <div className="about-foot">
          <div className="about-stack">
            <span>Tauri 2</span>
            <span>React 19</span>
            <span>Rust</span>
            <span>{a.ocrStack}</span>
            <span>{a.ffmpegStack}</span>
          </div>
          <div className="about-links">
            <button type="button" onClick={() => openExternal(REPO_URL)}>
              <GithubIcon size={13} />
              <span>{a.repo}</span>
            </button>
            <button type="button" onClick={() => openExternal(RELEASES_URL)}>
              <span>{a.releases}</span>
            </button>
            <button type="button" onClick={() => openExternal(ISSUES_URL)}>
              <span>{a.issues}</span>
            </button>
            <button type="button" onClick={() => openExternal(PRIVACY_URL)}>
              <span>{a.privacyLink}</span>
            </button>
          </div>
        </div>
      </section>
    </div>
  );
}
