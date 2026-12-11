맥 · 윈도우 · 우분투용 화면 캡처 · 주석 편집 · 로컬 OCR · 다중 QR 인식 · 화면 녹화 도구 Godseon Snap __VERSION__.
사용법은 [README](https://github.com/__REPO__#readme) ([English](https://github.com/__REPO__/blob/main/README.en.md)).

### 변경 사항 · What's New

- **캡처·녹화 영역 선택 시작 시 하단 오버레이 툴바 자동 숨김**
  - 영역 캡처(`region`) 및 영역 녹화(`record_region`) 오버레이에서 마우스를 눌러 드래그를 시작하는 즉시 하단 중앙 툴바를 닫아 화면 하단 영역 선택을 가리지 않도록 개선
  - 2px 미만 단순 클릭, `pointercancel`, `Backspace`/`Delete`로 선택을 취소하면 하단 툴바가 다시 표시되며, 창 캡처·창 녹화 모드에서는 기존처럼 유지

- **Hide bottom overlay toolbar when starting region selection**
  - Automatically hides the bottom-center overlay toolbar as soon as dragging begins in region capture (`region`) and region recording (`record_region`) modes so bottom screen areas are never obstructed
  - Restores the toolbar if selection is canceled via sub-2px click, `pointercancel`, or `Backspace`/`Delete`, while keeping window capture/recording behavior unchanged

**전체 변경 이력 · Full Changelog:** https://github.com/__REPO__/compare/v1.0.0...v__VERSION__

### 설치 파일 · Downloads

| OS | 파일 |
|---|---|
| macOS (Apple Silicon) | `GodseonSnap-__VERSION__-macos-arm64.dmg` |
| Windows 10 / 11 (x64) | **[Microsoft Store](https://apps.microsoft.com/detail/9MT461H9HCDL)** (MSIX — Microsoft 인증 · 서명) |
| Ubuntu 24.04 (x64) | `GodseonSnap-__VERSION__-linux-amd64.deb` · `.AppImage` |

### 안내 · Notes

- 오프라인 한국어 · 영어 ONNX OCR 모델은 설치 파일에 기본 포함되어 있습니다.
- 화면 녹화(MP4 H.264 · H.265/HEVC · GIF · WebM)를 사용할 때만 시스템의 FFmpeg가 필요합니다 (`brew install ffmpeg` / `winget install --id Gyan.FFmpeg -e` / `sudo apt install ffmpeg`).
- Windows: **[Microsoft Store](https://apps.microsoft.com/detail/9MT461H9HCDL) (MSIX)** 로 배포합니다 — Microsoft 인증 · 서명 및 자동 업데이트가 적용되며, `godseonsnap://` URL 스킴과 로그인 자동 실행(`StartupTask`)을 포함합니다.
- macOS: Apple Silicon 전용, 고정 자체 서명(미공증)입니다 — 처음 열 때 막히면 시스템 설정 → 개인정보 보호 및 보안 → **그래도 열기**, 또는 `xattr -dr com.apple.quarantine "/Applications/Godseon Snap.app"`. 구버전(`v0.1.6` 이하 ad-hoc)에서 올라오는 경우에만 화면 기록 목록에서 `-`로 제거 후 다시 추가하고 재시작하면, `v0.1.7` 이후 업데이트부터는 권한이 유지됩니다.
- Ubuntu 빌드는 아직 실기기 검증 전입니다 — Ubuntu builds are not verified on real machines yet.

라이선스 · License: [MIT](https://github.com/__REPO__/blob/main/LICENSE)
