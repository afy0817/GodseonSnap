맥 · 윈도우 · 우분투용 화면 캡처 · 주석 편집 · 로컬 OCR · 다중 QR 인식 · 화면 녹화 도구 Godseon Snap __VERSION__.
사용법은 [README](https://github.com/__REPO__#readme) ([English](https://github.com/__REPO__/blob/main/README.en.md)).

### 변경 사항 · What's New

- **Godseon Snap 1.0.0 정식 출시 및 Microsoft Store 정식 게시 반영**
  - Windows 배포를 [Microsoft Store](https://apps.microsoft.com/detail/9MT461H9HCDL) (MSIX, Product ID `9MT461H9HCDL`) 정식 게시 기준으로 통합하고, 정식 태그마다 `msstore-cli`로 Microsoft Store에 자동 제출되도록 연동
  - Windows 공식 MIT Microsoft ONNX Runtime 1.32.0 동봉, MSIX `StartupTask` 로그인 자동 실행, `godseonsnap://` 프로토콜 등록, 스토어 관리 업데이트 자동 감지(`GetCurrentPackageFullName` 기반 앱 내 GitHub 업데이트 UI 숨김) 적용
  - `README.md` · `README.en.md` · `docs/SPEC.md` · 릴리즈 노트에 Microsoft Store 링크를 반영하고 구 Inno Setup · SignPath 문구 및 `-windows-setup.exe` 다운로드 분기를 정리, Windows CI `ORT_ROOT_POSIX` 환경변수 전달 수정 포함

- **Godseon Snap 1.0.0 stable release & Microsoft Store listing**
  - Finalized Windows distribution on the [Microsoft Store](https://apps.microsoft.com/detail/9MT461H9HCDL) (MSIX, Product ID `9MT461H9HCDL`) with automated `msstore-cli` submissions on every stable tag
  - Ships official MIT Microsoft ONNX Runtime 1.32.0, Windows MSIX `StartupTask` launch-at-login, `godseonsnap://` protocol registration, and packaged-app detection (`GetCurrentPackageFullName`) to hide in-app GitHub update checks when managed by the Store
  - Updated `README.md`, `README.en.md`, `docs/SPEC.md`, and release notes with the live Microsoft Store link, removed deprecated Inno Setup / SignPath references and `-windows-setup.exe` update lookup, and included the Windows CI `ORT_ROOT_POSIX` fix

**전체 변경 이력 · Full Changelog:** https://github.com/__REPO__/compare/v0.1.9...v__VERSION__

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
