맥 · 윈도우 · 우분투용 화면 캡처 · 주석 편집 · 로컬 OCR · 다중 QR 인식 · 화면 녹화 도구 Godseon Snap __VERSION__.
사용법은 [README](https://github.com/__REPO__#readme) ([English](https://github.com/__REPO__/blob/main/README.en.md)).

### 변경 사항 · What's New

- **앱 표시 이름 `Godseon Snap` 통일 및 전 OS 검색 메타데이터 보강**
  - Windows 시작 메뉴·macOS Spotlight·Ubuntu 런처에서 `snap`, `screenshot`, `스크린샷`, `캡처`, `녹화`, `OCR`, `QR`, `갓선` 등으로 바로 검색되도록 표시 이름을 `Godseon Snap`으로 통일하고 OS별 설명·코멘트·키워드 메타데이터를 추가
  - 업그레이드 시 구 바로가기(`GodseonSnap.lnk`)와 구 자동 실행 항목(`GodseonSnap`)을 새 `Godseon Snap`으로 자동 정리·이관하며, 기존 설정(`com.godseon.snap`) · 저장 폴더(`Pictures/GodseonSnap`) · URL 스킴(`godseonsnap://`)은 그대로 유지

- **Windows 실기 호환성 전면 개선**
  - 멀티모니터 혼합 DPI 환경에서 물리 좌표 기준 오버레이·녹화 테두리·HUD·토스트 배치 및 전체 모니터 스티칭 수정, 음수 모니터 좌표 잘림 해결, 보조 모니터 전체화면 녹화 대상 고정
  - Windows WASAPI loopback 무음 구간 삭제·음성 믹싱 왜곡 해결(벽시계 기준 무음 패딩 및 선형 보간 리샘플링), FFmpeg Intel QSV/MediaFoundation `nv12`·H.264 HW 인코더 지원 및 WinGet FFmpeg 경로 자동 탐색 보강
  - Windows 라이트 테마 트레이 아이콘 대비, 오버레이 직각 모서리(`DWMWCP_DONOTROUND`) 및 포커스 확보, HUD/토스트/핀 비포커스 최상단 표시, 시스템·IME 창 필터, 클립보드·설정 저장 잠금 재시도, Windows 예약 파일명 방어, `PrintScreen`/`F1`~`F12`/`Super` 단축키 지원, 콜드 스타트 `godseonsnap://settings` 처리
  - Windows 설치 파일(`GodseonSnap.iss`) 상주 앱 자동 종료, 제거 시 자동 실행 레지스트리 정리, VC++ x64 런타임 자동 확인·설치 추가

- **Unified `Godseon Snap` display name, OS search metadata & Windows compatibility overhaul**
  - Renamed display name to `Godseon Snap` across Windows, macOS, and Ubuntu with localized descriptions, shortcut comments, Spotlight `MDItemKeywords`, and Linux `.desktop` `Keywords` so OS search matches `snap`, `screenshot`, `OCR`, `QR`, and recording terms, while preserving existing settings, save paths, URL scheme, and migrating legacy autostart entries automatically
  - Hardened Windows multi-monitor mixed-DPI physical placement & stitching, secondary-monitor fullscreen recording lock, WASAPI loopback wall-clock silence padding & linear resampling, QSV/MF `nv12` & WinGet FFmpeg auto-detection, light-theme tray icon, non-focusing floating HUDs/pins, clipboard/file retry guards, `PrintScreen`/`F1`–`F12`/`Super` shortcuts, cold-start `godseonsnap://settings`, and Inno Setup VC++ x64 runtime check + clean uninstall

**전체 변경 이력 · Full Changelog:** https://github.com/__REPO__/compare/v0.1.7...v__VERSION__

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
- macOS: Apple Silicon 전용, 고정 자체 서명(미공증)입니다 — 처음 열 때 막히면 시스템 설정 → 개인정보 보호 및 보안 → **그래도 열기**, 또는 `xattr -dr com.apple.quarantine "/Applications/Godseon Snap.app"`. 구버전(`v0.1.6` 이하 ad-hoc)에서 올라오는 경우에만 화면 기록 목록에서 `-`로 제거 후 다시 추가하고 재시작하면, `v0.1.7` 이후 업데이트부터는 권한이 유지됩니다.
- Ubuntu 빌드는 아직 실기기 검증 전입니다 — Ubuntu builds are not verified on real machines yet.

라이선스 · License: [MIT](https://github.com/__REPO__/blob/main/LICENSE)
