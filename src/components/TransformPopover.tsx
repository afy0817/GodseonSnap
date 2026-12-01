import { useState } from "react";
import type { UiMessages } from "../i18n";

interface ResizePopoverProps {
  t: UiMessages;
  currentWidth: number;
  currentHeight: number;
  onApply: (width: number, height: number) => void;
  onClose: () => void;
}

export function ResizePopover({ t, currentWidth, currentHeight, onApply, onClose }: ResizePopoverProps) {
  const [width, setWidth] = useState(currentWidth);
  const [height, setHeight] = useState(currentHeight);
  const [lockRatio, setLockRatio] = useState(true);
  const ratio = currentWidth / Math.max(1, currentHeight);

  const handleWidthChange = (nextWidth: number) => {
    setWidth(nextWidth);
    if (lockRatio && nextWidth > 0) {
      setHeight(Math.max(1, Math.round(nextWidth / ratio)));
    }
  };

  const handleHeightChange = (nextHeight: number) => {
    setHeight(nextHeight);
    if (lockRatio && nextHeight > 0) {
      setWidth(Math.max(1, Math.round(nextHeight * ratio)));
    }
  };

  return (
    <div className="transform-popover">
      <div className="popover-title">{t.transform.resizeTitle}</div>
      <div className="popover-grid">
        <label>
          <span>{t.transform.widthPx}</span>
          <input
            type="number"
            min={1}
            max={16000}
            value={width}
            onChange={(event) => handleWidthChange(Number(event.target.value))}
          />
        </label>
        <label>
          <span>{t.transform.heightPx}</span>
          <input
            type="number"
            min={1}
            max={16000}
            value={height}
            onChange={(event) => handleHeightChange(Number(event.target.value))}
          />
        </label>
      </div>
      <label className="check-row">
        <input
          type="checkbox"
          checked={lockRatio}
          onChange={(event) => setLockRatio(event.target.checked)}
        />
        {t.transform.lockRatio}
      </label>
      <div className="popover-actions">
        <button type="button" onClick={onClose}>
          {t.transform.cancel}
        </button>
        <button
          type="button"
          className="primary"
          disabled={width < 1 || height < 1}
          onClick={() => onApply(width, height)}
        >
          {t.transform.apply}
        </button>
      </div>
    </div>
  );
}

interface ExpandPopoverProps {
  t: UiMessages;
  onApply: (top: number, right: number, bottom: number, left: number, fillColor: string) => void;
  onClose: () => void;
}

export function ExpandPopover({ t, onApply, onClose }: ExpandPopoverProps) {
  const [top, setTop] = useState(40);
  const [right, setRight] = useState(40);
  const [bottom, setBottom] = useState(40);
  const [left, setLeft] = useState(40);
  const [bgMode, setBgMode] = useState<"transparent" | "solid">("solid");
  const [color, setColor] = useState("#181b21");

  return (
    <div className="transform-popover">
      <div className="popover-title">{t.transform.expandTitle}</div>
      <div className="popover-grid">
        <label>
          <span>{t.transform.topPx}</span>
          <input type="number" min={0} max={4000} value={top} onChange={(e) => setTop(Number(e.target.value))} />
        </label>
        <label>
          <span>{t.transform.rightPx}</span>
          <input type="number" min={0} max={4000} value={right} onChange={(e) => setRight(Number(e.target.value))} />
        </label>
        <label>
          <span>{t.transform.bottomPx}</span>
          <input type="number" min={0} max={4000} value={bottom} onChange={(e) => setBottom(Number(e.target.value))} />
        </label>
        <label>
          <span>{t.transform.leftPx}</span>
          <input type="number" min={0} max={4000} value={left} onChange={(e) => setLeft(Number(e.target.value))} />
        </label>
      </div>
      <div className="popover-bg-row">
        <span>{t.transform.background}</span>
        <select
          value={bgMode}
          onChange={(event) => setBgMode(event.target.value as "transparent" | "solid")}
        >
          <option value="solid">{t.transform.solid}</option>
          <option value="transparent">{t.transform.transparent}</option>
        </select>
        {bgMode === "solid" && (
          <input
            type="color"
            className="color-input"
            value={color}
            onChange={(event) => setColor(event.target.value)}
          />
        )}
      </div>
      <div className="popover-actions">
        <button type="button" onClick={onClose}>
          {t.transform.cancel}
        </button>
        <button
          type="button"
          className="primary"
          onClick={() => onApply(top, right, bottom, left, bgMode === "transparent" ? "transparent" : color)}
        >
          {t.transform.apply}
        </button>
      </div>
    </div>
  );
}
