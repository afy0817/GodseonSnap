맥 · 윈도우 · 우분투용 화면 캡처 · 주석 편집 · 로컬 OCR · 다중 QR 인식 · 화면 녹화 도구 GodseonSnap __VERSION__.
사용법은 [README](https://github.com/__REPO__#readme) ([English](https://github.com/__REPO__/blob/main/README.en.md)).

### 변경 사항 · What's New

- **설정 상단 일반 섹션 정리 및 안내 문구 명확화**
  - 라벨 없이 노출되던 `트레이로 최소화 | 즉시 종료` 옵션을 제거하고, 메인 창 닫기 시 항상 트레이·메뉴바로 숨기도록 고정(완전 종료는 트레이 메뉴 `종료` · macOS `Cmd+Option+Q`)
  - 하단 `캡처 기본값`의 `캡처 후 동작`과 겹쳐 보이던 `복사 후 편집 창 자동 닫기` 옵션을 제거
  - `일반` 섹션에 `로그인 시 자동 실행` 즉시 적용 안내와 창 닫기 시 트레이·메뉴바 상주 및 완전 종료 안내 문구 추가(구버전 `settings.json` 호환 유지)

- **Simplify General settings & clarify option descriptions**
  - Removed the unlabeled **Minimize to tray / Quit immediately** toggle so closing the main window always hides to the tray/menu bar (use the tray menu or `Cmd+Option+Q` on macOS to quit completely)
  - Removed the redundant **Hide editor window after copying** option that overlapped with **After capture** settings
  - Added clear hints under **General** explaining immediate login-autostart updates and tray/menu-bar residency (preserves compatibility with existing `settings.json`)

**전체 변경 이력 · Full Changelog:** https://github.com/__REPO__/compare/v0.1.4...v__VERSION__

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
