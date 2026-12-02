맥 · 윈도우 · 우분투용 화면 캡처 · 주석 편집 · 로컬 OCR · 다중 QR 인식 · 화면 녹화 도구 GodseonSnap __VERSION__.
사용법은 [README](https://github.com/__REPO__#readme) ([English](https://github.com/__REPO__/blob/main/README.en.md)).

### 변경 사항 · What's New

- **macOS 고정 코드 서명 적용 (업데이트 시 화면 기록 권한 유지)**
  - `ad-hoc` 서명(매 빌드마다 `cdhash` 변경) 대신 고정 자체 서명 코드 서명 인증서(`identifier "com.godseon.snap" and certificate leaf`)로 서명하도록 릴리즈 파이프라인 전환
  - `v0.1.7` 설치 후 화면 기록 권한을 한 번만 허용해 두면 이후 새 버전 업데이트 시 권한을 지웠다 다시 등록하지 않아도 유지됨

- **토스트 UI 개선 및 릴리즈 빌드 최적화**
  - 상단 토스트 메시지의 닫기(`X`) 버튼을 본문 줄 수·액션 버튼 배치와 무관하게 항상 우상단에 고정
  - 데스크톱에서 불필요한 `staticlib`/`cdylib` 중복 ThinLTO 링크 제거, 프론트엔드 이중 빌드 생략, `cargo test --release --lib` 전환, macOS `MACOSX_DEPLOYMENT_TARGET=13.4` 통일 및 Windows/Linux 컴파일 경고 제거

- **Stable macOS code signing, toast close-button layout & faster CI builds**
  - Switched macOS release signing from ad-hoc (`cdhash`) to a persistent self-signed code-signing identity so Screen Recording permission persists across future updates after granting once on `v0.1.7`
  - Pinned the toast close (`X`) button consistently to the top-right corner regardless of message wrapping or action buttons
  - Removed unused `staticlib`/`cdylib` ThinLTO linking, eliminated duplicate frontend builds and macOS deployment-target recompilation in CI, and fixed a Windows/Linux `dead_code` warning

**전체 변경 이력 · Full Changelog:** https://github.com/__REPO__/compare/v0.1.6...v__VERSION__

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
- macOS: Apple Silicon 전용, 고정 자체 서명(미공증)입니다 — 처음 열 때 막히면 시스템 설정 → 개인정보 보호 및 보안 → **그래도 열기**, 또는 `xattr -dr com.apple.quarantine /Applications/GodseonSnap.app`. 구버전(`v0.1.6` 이하 ad-hoc)에서 올라오는 경우에만 화면 기록 목록에서 `-`로 제거 후 다시 추가하고 재시작하면, `v0.1.7` 이후 업데이트부터는 권한이 유지됩니다.
- Windows · Ubuntu 빌드는 아직 실기기 검증 전입니다 — Windows and Ubuntu builds are not verified on real machines yet.

라이선스 · License: [MIT](https://github.com/__REPO__/blob/main/LICENSE)
