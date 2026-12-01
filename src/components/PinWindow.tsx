import { useEffect, useRef, useState, type MouseEvent as ReactMouseEvent, type WheelEvent as ReactWheelEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { LogicalSize, getCurrentWindow } from "@tauri-apps/api/window";
import { save } from "@tauri-apps/plugin-dialog";
import { clamp } from "../overlayMath";
import { invokeBinary } from "../ipcBinary";
import type { PinMetadata } from "../types";
import { useWindowMessages } from "../useLocale";

interface PinWindowProps {
  pinId: number;
}

interface ContextMenuState {
  x: number;
  y: number;
}

const OPACITY_PRESETS = [1, 0.8, 0.6, 0.4];

export default function PinWindow({ pinId }: PinWindowProps) {
  const t = useWindowMessages();
  const [meta, setMeta] = useState<PinMetadata | null>(null);
  const [imageUrl, setImageUrl] = useState<string | null>(null);
  const [opacity, setOpacity] = useState(1);
  const [menu, setMenu] = useState<ContextMenuState | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  const rawBytesRef = useRef<Uint8Array | null>(null);
  const urlRef = useRef<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    async function load() {
      const [pinMeta, pngBuffer] = await Promise.all([
        invoke<PinMetadata>("get_pin_meta", { pinId }),
        invoke<ArrayBuffer>("get_pin_image", { pinId }),
      ]);
      if (cancelled) return;
      rawBytesRef.current = new Uint8Array(pngBuffer);
      const blob = new Blob([pngBuffer], { type: "image/png" });
      const nextUrl = URL.createObjectURL(blob);
      urlRef.current = nextUrl;
      setMeta(pinMeta);
      setImageUrl(nextUrl);
    }

    load().catch(() => {
      void invoke("close_pin_window", { pinId });
    });

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        void invoke("close_pin_window", { pinId });
      }
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => {
      cancelled = true;
      window.removeEventListener("keydown", handleKeyDown);
      if (urlRef.current) {
        URL.revokeObjectURL(urlRef.current);
      }
    };
  }, [pinId]);

  const showToast = (text: string) => {
    setToast(text);
    window.setTimeout(() => setToast(null), 1600);
  };

  const handleWheel = async (event: ReactWheelEvent<HTMLDivElement>) => {
    event.preventDefault();
    if (event.shiftKey) {
      const step = event.deltaY < 0 ? 0.1 : -0.1;
      setOpacity((prev) => {
        const next = Math.round(clamp(prev + step, 0.2, 1) * 10) / 10;
        showToast(t.pin.opacityToast(Math.round(next * 100)));
        return next;
      });
      return;
    }
    if (!meta) return;
    const factor = event.deltaY < 0 ? 1.1 : 0.9;
    const ratio = meta.width / Math.max(1, meta.height);
    const nextW = Math.round(clamp(window.innerWidth * factor, 120, 2400));
    const nextH = Math.max(80, Math.round(nextW / ratio));
    await getCurrentWindow().setSize(new LogicalSize(nextW, nextH));
  };

  const handleContextMenu = (event: ReactMouseEvent<HTMLDivElement>) => {
    event.preventDefault();
    setMenu({
      x: Math.min(event.clientX, Math.max(8, window.innerWidth - 170)),
      y: Math.min(event.clientY, Math.max(8, window.innerHeight - 196)),
    });
  };

  const handleCopy = async () => {
    setMenu(null);
    if (!rawBytesRef.current) return;
    await invokeBinary("copy_png_to_clipboard", rawBytesRef.current, {
      respectCloseAfterCopy: false,
    });
    showToast(t.pin.copiedToast);
  };

  const handleSave = async () => {
    setMenu(null);
    if (!rawBytesRef.current || !meta) return;
    const filePath = await save({
      defaultPath: `GodseonSnap-Pin-${meta.id}.png`,
      filters: [
        { name: "PNG Image", extensions: ["png"] },
        { name: "JPEG Image", extensions: ["jpg", "jpeg"] },
        { name: "WebP Image", extensions: ["webp"] },
      ],
    });
    if (!filePath) return;
    await invokeBinary<string>("save_png_as", rawBytesRef.current, { path: filePath });
    showToast(t.pin.savedToast);
  };

  return (
    <div
      className="pin-root"
      style={{ opacity }}
      onPointerDown={(event) => {
        if (menu) {
          setMenu(null);
          return;
        }
        if (event.button === 0) {
          void getCurrentWindow().startDragging();
        }
      }}
      onWheel={(event) => void handleWheel(event)}
      onContextMenu={handleContextMenu}
    >
      {imageUrl && <img src={imageUrl} alt={meta?.title ?? "Pinned"} className="pin-image" draggable={false} />}

      <button
        type="button"
        className="pin-close-btn"
        title={t.pin.closeTitle}
        onPointerDown={(event) => event.stopPropagation()}
        onClick={() => void invoke("close_pin_window", { pinId })}
      >
        ×
      </button>

      {toast && <div className="pin-toast">{toast}</div>}

      {menu && (
        <div
          className="pin-context-menu"
          style={{ left: `${menu.x}px`, top: `${menu.y}px` }}
          onPointerDown={(event) => event.stopPropagation()}
        >
          <button type="button" onClick={() => void handleCopy()}>
            {t.pin.copyToClipboard}
          </button>
          <button type="button" onClick={() => void handleSave()}>
            {t.pin.saveToFile}
          </button>
          <div className="pin-menu-divider" />
          <div className="pin-opacity-row">
            {OPACITY_PRESETS.map((val) => (
              <button
                key={val}
                type="button"
                className={Math.abs(opacity - val) < 0.05 ? "active" : ""}
                onClick={() => {
                  setOpacity(val);
                  setMenu(null);
                }}
              >
                {Math.round(val * 100)}%
              </button>
            ))}
          </div>
          <div className="pin-menu-divider" />
          <button
            type="button"
            className="danger-btn"
            onClick={() => void invoke("close_pin_window", { pinId })}
          >
            {t.pin.closePin}
          </button>
        </div>
      )}
    </div>
  );
}
