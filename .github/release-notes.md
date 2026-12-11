맥 · 윈도우 · 우분투용 화면 캡처 · 주석 편집 · 로컬 OCR · 다중 QR 인식 · 화면 녹화 도구 Godseon Snap __VERSION__.
사용법은 [README](https://github.com/__REPO__#readme) ([English](https://github.com/__REPO__/blob/main/README.en.md)).

### 변경 사항 · What's New

- **상단 헤더 `앱 정보` 버튼 및 앱 정보 모달 추가**
  - 상단 헤더 `설정` 버튼 옆에 `앱 정보` 버튼을 추가해 현재 버전 · `MIT License` 배지 · 개발자(`GodSeon`, `@afy0817`) · 카피라이트 · 로컬 처리 개인정보 보호 안내 · 기술 스택(`Tauri 2` · `React 19` · `Rust` · `ONNX Runtime` · `FFmpeg`)을 한눈에 확인할 수 있도록 구성
  - 모달 하단에 `GitHub 저장소` · `릴리즈 노트` · `버그 제보 · 제안` · `개인정보 처리방침` 바로가기 버튼 추가 (한국어 · 영어 UI 지원)

- **Add `About` button and App Info modal in header**
  - Added an `About` button next to `Settings` in the top header opening a centered modal with app version, `MIT License` badge, developer (`GodSeon`, `@afy0817`), copyright, local-only privacy summary, and core tech stack (`Tauri 2`, `React 19`, `Rust`, `ONNX Runtime`, `FFmpeg`)
  - Added quick links to `GitHub Repository`, `Release Notes`, `Report Issue`, and `Privacy Policy` in both Korean and English

**전체 변경 이력 · Full Changelog:** https://github.com/__REPO__/compare/v1.0.1...v__VERSION__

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
