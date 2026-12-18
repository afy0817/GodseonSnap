맥 · 윈도우 · 우분투용 화면 캡처 · 주석 편집 · 로컬 OCR · 다중 QR 인식 · 화면 녹화 도구 Godseon Snap __VERSION__.
사용법은 [README](https://github.com/__REPO__#readme) ([English](https://github.com/__REPO__/blob/main/README.en.md)).

### 변경 사항 · What's New

- **캡처 후 자동 파일 저장 옵션 및 밀리초 파일명 템플릿(`{ms}`) 추가** (#1)
  - 설정 `캡처 후 동작`에 `파일로 저장`(기본 꺼짐) 옵션을 추가해 스틸 캡처 직후 `파일 저장` 폴더 · 템플릿 · 포맷(PNG · JPEG · WebP) 설정으로 자동 저장 가능
  - 파일명 템플릿에 3자리 밀리초 토큰 `{ms}`를 추가하고 기본 템플릿을 `GodseonSnap_{date}_{time}_{ms}`로 변경 (구 기본값 `GodseonSnap_{date}_{time}_{app}_{seq}`는 1회 자동 이관, 사용자 커스텀 템플릿 유지)
- **녹화 완료 토스트 `폴더 열기` · `경로 복사` 클릭 시 즉시 닫힘** (#2)
  - 우하단 녹화 완료 토스트에서 `폴더 열기` 또는 `경로 복사` 실행이 완료되면 5초 타이머를 기다리지 않고 토스트 창이 바로 닫히도록 개선

- **Auto-save to file after capture & millisecond filename template (`{ms}`)** (#1)
  - Added an independent `Save to file` option (off by default) under `After capture` settings, sharing the configured `Saving Files` directory, filename template, and image format (PNG / JPEG / WebP)
  - Added a 3-digit millisecond token (`{ms}`) and updated the default filename template to `GodseonSnap_{date}_{time}_{ms}` (automatically migrates the previous default once while preserving custom templates)
- **Close recording toast immediately on `Open Folder` or `Copy Path`** (#2)
  - Automatically closes the bottom-right recording completion toast right after `Open Folder` or `Copy Path` finishes instead of waiting for the 5-second countdown

**전체 변경 이력 · Full Changelog:** https://github.com/__REPO__/compare/v1.0.2...v__VERSION__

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
