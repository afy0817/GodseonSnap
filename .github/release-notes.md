맥 · 윈도우 · 우분투용 화면 캡처 · 주석 편집 · 로컬 OCR · 다중 QR 인식 · 화면 녹화 도구 GodseonSnap __VERSION__.
사용법은 [README](https://github.com/__REPO__#readme) ([English](https://github.com/__REPO__/blob/main/README.en.md)).

### 변경 사항 · What's New

- **macOS 네이티브 풀스크린(`⌃⌘F` Space) 캡처 버그 수정**
  - 캡처 오버레이(`overlay-*`)와 플로팅 창(`countdown`, `record-border`, `record-toast`, `pin-*`)에 `CanJoinAllSpaces | FullScreenAuxiliary | Auxiliary`와 적절한 윈도우 레벨(`NSScreenSaverWindowLevel` · `NSPopUpMenuWindowLevel` · `NSFloatingWindowLevel`)을 적용해 다른 앱의 풀스크린 Space 위에서도 바로 표시되도록 수정
  - 백그라운드 숨김 및 캡처 · 지연 캡처 · 녹화 시작 시 `ActivationPolicy::Accessory`로 전환하고 편집창 표시 시 `Regular`로 복구하며, 편집창을 띄우지 않고 캡처 완료·취소 시 직전 풀스크린 앱으로 포커스를 되돌리도록 수정
  - GodseonSnap 편집창 자체가 풀스크린 상태일 때 캡처 시작 · 트레이 숨김 시 먼저 풀스크린을 안전하게 해제한 뒤 숨기도록 수정
  - 멀티 모니터 환경에서 커서가 위치한 모니터의 오버레이 창을 우선 포커스하도록 개선

- **Fix macOS native full-screen (`⌃⌘F` Space) capture**
  - Configured capture overlays (`overlay-*`) and floating windows (`countdown`, `record-border`, `record-toast`, `pin-*`) with `CanJoinAllSpaces | FullScreenAuxiliary | Auxiliary` and elevated window levels (`NSScreenSaverWindowLevel`, `NSPopUpMenuWindowLevel`, `NSFloatingWindowLevel`) so they appear directly over full-screen app Spaces
  - Switched `NSApplication` activation policy dynamically to `Accessory` while hidden or capturing/recording and back to `Regular` when opening the editor, returning focus to the previous full-screen app when closing overlays without opening the editor
  - Exited native full-screen safely before hiding the GodseonSnap main window when starting a capture or hiding to the tray
  - Focused the capture overlay on the monitor containing the cursor first in multi-monitor setups

**전체 변경 이력 · Full Changelog:** https://github.com/__REPO__/compare/v0.1.3...v__VERSION__

### 설치 파일 · Downloads

| OS | 파일 |
|---|---|
| macOS (Apple Silicon) | `GodseonSnap-__VERSION__-macos-arm64.dmg` |
| Windows 10 / 11 (x64) | `GodseonSnap-__VERSION__-windows-setup.exe` (설치) · `-windows-portable.zip` (압축만 풀어 실행) |
| Ubuntu 24.04 (x64) | `GodseonSnap-__VERSION__-linux-amd64.deb` · `.AppImage` |

### 안내 · Notes

- 오프라인 한국어 · 영어 ONNX OCR 모델은 설치 파일에 기본 포함되어 있습니다.
- 화면 녹화(MP4 H.264 · H.265/HEVC · GIF · WebM)를 사용할 때만 시스템의 FFmpeg가 필요합니다 (`brew install ffmpeg` / `winget install --id Gyan.FFmpeg -e` / `sudo apt install ffmpeg`).
- Windows: SignPath Foundation 인증서로 서명합니다 ([Code signing policy](https://github.com/__REPO__#code-signing-policy)). 서명 전 빌드에서 “Windows의 PC 보호” 창이 뜨면 **추가 정보** → **실행** (SmartScreen: More info → Run anyway).
- macOS: Apple Silicon 전용, 아직 공증 전(`ad-hoc` 서명)입니다 — 처음 열 때 막히면 시스템 설정 → 개인정보 보호 및 보안 → **그래도 열기**, 또는 `xattr -dr com.apple.quarantine /Applications/GodseonSnap.app`. 새 버전으로 덮어쓴 뒤 화면 기록 권한이 풀리면 목록에서 `-`로 제거 후 다시 추가(또는 `tccutil reset ScreenCapture com.godseon.snap`)하고 앱을 재시작하세요.
- Windows · Ubuntu 빌드는 아직 실기기 검증 전입니다 — Windows and Ubuntu builds are not verified on real machines yet.

라이선스 · License: [MIT](https://github.com/__REPO__/blob/main/LICENSE)
