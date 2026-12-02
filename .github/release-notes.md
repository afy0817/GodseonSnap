맥 · 윈도우 · 우분투용 화면 캡처 · 주석 편집 · 로컬 OCR · 다중 QR 인식 · 화면 녹화 도구 GodseonSnap __VERSION__.
사용법은 [README](https://github.com/__REPO__#readme) ([English](https://github.com/__REPO__/blob/main/README.en.md)).

### 변경 사항 · What's New

- **캡처 후 동작 체크 옵션 추가 (클립보드에 복사 · 편집창 띄우기)**
  - 설정 화면 `캡처 기본값` 섹션에 **클립보드에 복사**, **편집창 띄우기** 체크박스 2개를 추가(기본값 둘 다 켜짐)
  - 영역 · 창 · 전체 화면 · 직전 영역 재캡처 · 지연 캡처 완료 시 두 설정에 따라 클립보드 복사 및 편집창 포커스를 각각 분기
  - **편집창 띄우기**를 꺼두면 오버레이만 닫고 앱은 종료되지 않은 채 트레이 백그라운드에 상주 유지(나중에 트레이에서 창을 열면 방금 찍은 이미지가 로드된 상태로 표시)
  - 클립보드에서 이미지 열기 동작은 재복사하지 않고 항상 편집창을 표시

- **Configurable post-capture actions (Copy to clipboard & Open editor window)**
  - Added **Copy to clipboard** and **Open editor window** checkboxes under **Capture Defaults** in Settings (both enabled by default)
  - Applies both options after region, window, fullscreen, last-region recapture, and delayed captures
  - When **Open editor window** is unchecked, the overlay closes while the app stays running in the background tray (opening the window later displays the latest captured image)
  - Loading an image from the clipboard always opens the editor without re-copying

**전체 변경 이력 · Full Changelog:** https://github.com/__REPO__/compare/v0.1.2...v__VERSION__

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
