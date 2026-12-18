import assert from "node:assert/strict";
import test from "node:test";
import { MESSAGES, resolveLocale } from "./i18n.ts";

test("resolveLocale respects explicit preference and auto system locale", () => {
  assert.equal(resolveLocale("ko", "en-US"), "ko");
  assert.equal(resolveLocale("en", "ko-KR"), "en");
  assert.equal(resolveLocale("auto", "ko-KR"), "ko");
  assert.equal(resolveLocale("auto", "en-US"), "en");
});

test("Korean and English message dictionaries have identical keys across all sections", () => {
  const koSections = Object.keys(MESSAGES.ko).sort();
  const enSections = Object.keys(MESSAGES.en).sort();
  assert.deepEqual(koSections, enSections);

  for (const section of koSections) {
    const koObj = MESSAGES.ko[section as keyof typeof MESSAGES.ko];
    const enObj = MESSAGES.en[section as keyof typeof MESSAGES.en];
    assert.deepEqual(
      Object.keys(koObj).sort(),
      Object.keys(enObj).sort(),
      `Key mismatch in i18n section "${section}"`,
    );
  }
});

test("captureDone formats clipboard and auto-save status combinations", () => {
  assert.equal(MESSAGES.ko.banners.captureDone(800, 600, false, null), "캡처를 완료했어요 (800 × 600)");
  assert.equal(
    MESSAGES.ko.banners.captureDone(800, 600, true, null),
    "캡처를 완료했어요 (800 × 600) · 클립보드에 복사됨",
  );
  assert.equal(
    MESSAGES.ko.banners.captureDone(800, 600, false, "/tmp/a.png"),
    "캡처를 완료했어요 (800 × 600) · 저장됨: /tmp/a.png",
  );
  assert.equal(
    MESSAGES.ko.banners.captureDone(800, 600, true, "/tmp/a.png"),
    "캡처를 완료했어요 (800 × 600) · 클립보드에 복사됨 · 저장됨: /tmp/a.png",
  );
  assert.equal(
    MESSAGES.en.banners.captureDone(800, 600, true, "/tmp/a.png"),
    "Captured (800 × 600) · Copied to clipboard · Saved: /tmp/a.png",
  );
});
