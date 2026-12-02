맥 · 윈도우 · 우분투용 화면 캡처 · 주석 편집 · 로컬 OCR · 다중 QR 인식 · 화면 녹화 도구 GodseonSnap __VERSION__.
사용법은 [README](https://github.com/__REPO__#readme) ([English](https://github.com/__REPO__/blob/main/README.en.md)).

### 변경 사항 · What's New

- **macOS 화면 기록 권한 사전 차단 · 앱 재시작 · 마이크 권한 수정**
  - 화면 기록 권한이 없거나 `ad-hoc` 서명 앱 업데이트 후 권한 해시가 풀린 상태에서 빈 회색 화면이 캡처되던 문제를 막고, 시스템 설정과 안내 배너를 바로 띄우도록 수정
  - 권한 배너에 **앱 재시작** 버튼 추가, 앱 메뉴에 **GodseonSnap 완전 종료**(`⌘⌥Q`) 추가 및 명시적 종료·재시작 이벤트가 차단되지 않도록 수정
  - macOS Hardened Runtime용 `Entitlements.plist`(`com.apple.security.device.audio-input`)와 `Info.plist`(`NSMicrophoneUsageDescription`, `NSScreenCaptureUsageDescription`)를 번들에 포함해 마이크·오디오 입력 녹화 권한 요청이 정상 동작하도록 수정
- **녹화 완료 토스트 5초 자동 닫힘 · 프로그레스 바**
  - 녹화 저장 완료 토스트 하단에 5초 카운트다운 프로그레스 바를 추가해 자동 닫힘 진행을 표시
  - 마우스를 올리면 프로그레스 바가 100%로 초기화되며 멈추고(창 닫힘 유지), 마우스가 벗어나면 5초 카운트다운을 처음부터 다시 진행

- **macOS screen recording permission guard, app restart & microphone entitlements**
  - Prevents capturing blank gray wallpaper frames when macOS Screen Recording permission is missing or invalidated after an `ad-hoc` update, opening System Settings with guidance instead
  - Added a **Restart App** button in the permission banner, a **Quit GodseonSnap** (`⌘⌥Q`) menu item, and allowed explicit exit/restart requests through `RunEvent::ExitRequested`
  - Bundled macOS Hardened Runtime `Entitlements.plist` (`com.apple.security.device.audio-input`) and `Info.plist` usage descriptions (`NSMicrophoneUsageDescription`, `NSScreenCaptureUsageDescription`) so audio-input recording prompts work properly
- **Recording-saved toast 5-second auto-dismiss with progress bar**
  - Added a bottom progress bar showing the 5-second auto-close countdown on the recording-saved toast
  - Hovering over the toast resets the progress bar to full and pauses closing; leaving restarts the 5-second countdown from the beginning

**전체 변경 이력 · Full Changelog:** https://github.com/__REPO__/compare/v0.1.1...v__VERSION__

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
