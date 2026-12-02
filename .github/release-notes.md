맥 · 윈도우 · 우분투용 화면 캡처 · 주석 편집 · 로컬 OCR · 다중 QR 인식 · 화면 녹화 도구 GodseonSnap __VERSION__.
사용법은 [README](https://github.com/__REPO__#readme) ([English](https://github.com/__REPO__/blob/main/README.en.md)).

### 변경 사항 · What's New

- **상단 알림 플로팅 토스트 전환**
  - 설정 저장 · 복사 · 캡처 완료 · 에러 · 새 버전 알림 · macOS 화면 기록 권한 경고 · Wayland 안내를 앱 화면 크기를 밀지 않는 상단 플로팅 토스트로 변경
  - 상태 토스트는 4초 후 자동 닫힘(마우스 호버 시 일시정지, 같은 메시지 연속 발생 시 타이머 초기화)과 닫기 버튼 제공

- **로그인 자동 실행 시 백그라운드 시작**
  - OS 로그인 시 자동 실행으로 시작할 때(`--background`) 메인 창과 macOS Dock 아이콘 없이 트레이·메뉴바에서 조용히 시작하도록 변경(직접 앱 실행 시에는 메인 창 바로 표시)
  - 기존 버전에서 이미 `로그인 시 자동 실행`을 켜둔 경우에도 앱 시작 시 `--background` 인자를 자동 반영

- **Floating toast notifications & background login autostart**
  - Converted top notifications (settings saved, capture/copy status, errors, update alerts, macOS Screen Recording permission warning, and Wayland notice) into floating overlay toasts so window layout size never shifts
  - Status toasts auto-dismiss after 4 seconds (pausing on hover, resetting on repeated messages) with a manual close button
  - Launch at login now passes `--background` so GodseonSnap starts silently in the tray/menu bar without showing the main window or macOS Dock icon (direct manual launches still open the main window)
  - Automatically syncs existing autostart entries from previous versions to include `--background`

**전체 변경 이력 · Full Changelog:** https://github.com/__REPO__/compare/v0.1.5...v__VERSION__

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
