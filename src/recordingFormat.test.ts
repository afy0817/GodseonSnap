import assert from "node:assert/strict";
import test from "node:test";
import {
  formatElapsedTime,
  formatFileSize,
  formatRecordingFormatLabel,
} from "./recordingFormat.ts";

test("formatRecordingFormatLabel returns readable format badges", () => {
  assert.equal(formatRecordingFormatLabel("mp4"), "MP4");
  assert.equal(formatRecordingFormatLabel("mp4_h265"), "MP4 H.265");
  assert.equal(formatRecordingFormatLabel("gif"), "GIF");
  assert.equal(formatRecordingFormatLabel("webm"), "WEBM");
});

test("formatElapsedTime formats mm:ss and hh:mm:ss", () => {
  assert.equal(formatElapsedTime(0), "00:00");
  assert.equal(formatElapsedTime(65_000), "01:05");
  assert.equal(formatElapsedTime(3_661_000), "01:01:01");
});

test("formatFileSize formats bytes, KB, and MB", () => {
  assert.equal(formatFileSize(512), "512 B");
  assert.equal(formatFileSize(1536), "1.5 KB");
  assert.equal(formatFileSize(2 * 1024 * 1024), "2.00 MB");
});
