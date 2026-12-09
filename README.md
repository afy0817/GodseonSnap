# Godseon Snap

[English](README.en.md)

macOS · Windows · Linux(Ubuntu)용 빠른 화면 캡처 · 주석 편집 · 오프라인 OCR(한국어 · 영어) · 다중 QR 인식 · 화면 녹화 도구입니다.

## 주요 기능

- **스틸 캡처**: 정지 화면 영역 캡처(드래그 즉시 캡처 · 픽셀 돋보기 · 4×~16× 줌 · 방향키 1px 커서 이동 · `Shift` 정사각형 · `C`/`Shift+C` 픽셀 색상 복사), 특정 창 캡처(경계 자동 감지 · 창 그림자 포함/제외), 현재 모니터 · 전체 모니터 통합 캡처, 지연(3 · 5 · 10초) 캡처, 직전 영역 재캡처, 클립보드 이미지 불러오기, 캡처 직후 자동 클립보드 복사
- **리본 툴바 편집기**: 화살표 · 직선 · 사각형 · 타원 · 펜 · 형광펜(실시간 브러시 크기 가이드) · 텍스트(한글 폰트 · 외곽선 · 배경색) · 순번 카운터(`1, 2, 3`) · 모자이크 · 가우시안 블러 · 개체 선택/이동/리사이즈/삭제 · Undo/Redo · 자르기 · 리사이즈 · 90° 회전 · 캔버스 확장
- **화면 유틸리티 · 오프라인 인식**: 항상 위 화면 핀 고정(드래그 이동 · 휠 크기 조절 · `Shift+휠` 투명도 · 우클릭 메뉴), 컬러 피커 스포이드(HEX/RGB 원클릭 복사), 편집기 우측 전용 인식 패널 — **번들 오프라인 ONNX OCR**(한국어 · 영어, 전체 및 드래그 영역 추출)과 **다중 · 로고 · 도트 · 컬러 QR 디코더**(캡처 직후 자동 감지 · 캔버스 `#1`/`#2` 위치 마커 · 개별 복사/브라우저 열기 · 일괄 복사)
- **화면 녹화**: 영역 · 전체 화면 · 특정 창 녹화, **MP4(H.264 · H.265/HEVC 하드웨어 인코더 자동 감지 + `hvc1` 태그) · GIF(2-pass 팔레트 최적화) · WebM** 출력, 무음 · 시스템 오디오 · 마이크 · 동시 녹음, 녹화 영역 외곽 테두리(영상 미포함), 상단바/트레이 아이콘 빨간 깜빡임(일시정지 시 주황색) · 클릭 즉시 중단 · 녹화 단축키 일시정지 토글, 즉시 기본 폴더 저장 + 우하단 완료 토스트(폴더 열기 · 경로 복사)
- **시스템 통합**: 트레이/메뉴바 상주(macOS `Cmd+Q` 백그라운드 상주), 글로벌 단축키 커스터마이징, URL 스킴(`godseonsnap://`), OS 네이티브 드래그 앤 드롭 전달, PNG · JPEG · WebP 저장 및 파일명 템플릿(`{date}`, `{time}`, `{app}`, `{seq}`), 한국어/English 전환, 로그인 시 자동 실행, GitHub 업데이트 확인

## URL 스킴

Raycast · Alfred · macOS 단축어 · 셸 스크립트에서 `godseonsnap://` URL로 캡처 · 녹화 동작을 바로 실행할 수 있습니다.

| URL | 동작 |
|---|---|
| `godseonsnap://open` · `godseonsnap://settings` | 메인 창 열기 · 설정 열기 |
| `godseonsnap://capture/region` | 영역 캡처 |
| `godseonsnap://capture/window` | 특정 창 캡처 |
| `godseonsnap://capture/fullscreen` (`?scope=all`) | 현재 모니터(또는 전체 모니터) 캡처 |
| `godseonsnap://capture/last-region` | 직전 영역 다시 캡처 |
| `godseonsnap://capture/delay?seconds=3&target=region` | 지연 캡처 (`seconds=3\|5\|10`, `target=region\|window\|current\|all`) |
| `godseonsnap://clipboard` | 클립보드 이미지 열기 |
| `godseonsnap://record/region` · `fullscreen` · `window` | 영역 · 전체 화면 · 특정 창 녹화 시작 |
| `godseonsnap://record/pause` · `stop` | 녹화 일시정지/재개 · 정지 및 저장 |

## 설치 · 준비

### 1. 설치 파일

[Releases](../../releases)에서 OS에 맞는 파일을 받습니다.

| OS | 파일 | 안내 |
|---|---|---|
| macOS (Apple Silicon) | `GodseonSnap-<버전>-macos-arm64.dmg` | 고정 자체 서명(공증 전). 처음 열 때 막히면 시스템 설정 → 개인정보 보호 및 보안 → **그래도 열기**, 또는 `xattr -dr com.apple.quarantine "/Applications/Godseon Snap.app"`. 화면 기록 권한 허용 필요 |
| Windows 10 / 11 (x64) | **Microsoft Store** (MSIX) | Microsoft Store에서 설치합니다 (Microsoft 인증 · 서명, 자동 업데이트, `godseonsnap://` 스킴, `StartupTask` 자동 실행 지원) |
| Ubuntu 24.04 (x64) | `GodseonSnap-<버전>-linux-amd64.deb` · `.AppImage` | X11 풀 기능, Wayland는 `xdg-desktop-portal` 폴백(앱 전역 단축키 · 임의 창 좌표 · 항상 위 핀은 Wayland 보안 모델상 제한됨) |

### 2. 화면 녹화용 FFmpeg 설치 (선택)

Godseon Snap은 FFmpeg를 동봉하지 않습니다. 스틸 캡처 · 주석 편집 · OCR · QR 인식은 FFmpeg 없이도 바로 동작하며, 화면 녹화를 사용할 때만 시스템에 설치된 FFmpeg를 자동 탐색합니다.

- macOS: `brew install ffmpeg`
- Windows: `winget install --id Gyan.FFmpeg -e`
- Ubuntu: `sudo apt install ffmpeg`
- macOS 시스템 오디오 녹음에는 가상 루프백 입력 장치(예: BlackHole 2ch)가 필요합니다.

## 개발 · 테스트

```bash
bash scripts/fetch-ocr-models.sh   # 번들 OCR 모델이 없을 때 준비 (src-tauri/resources/ocr/)
pnpm install
pnpm run test:ts                   # TypeScript 단위 테스트
pnpm run test:rust                 # Rust 단위 + QR/OCR/FFmpeg 통합 테스트
pnpm run build                     # TypeScript + Vite 빌드
pnpm run tauri dev                 # 개발 모드 실행
```

## Windows 배포 (Microsoft Store · MSIX)

- `v*` 태그마다 공식 MIT Microsoft ONNX Runtime 1.32.0 DLL · 오프라인 OCR 모델 · `packaging/windows/AppxManifest.xml`로 `.msix`를 만들어 워크플로 아티팩트(`msix-windows`)에 보관합니다.
- Partner Center 등록 및 Microsoft Entra ID 연결 후 GitHub Secrets(`MSSTORE_TENANT_ID` · `MSSTORE_CLIENT_ID` · `MSSTORE_CLIENT_SECRET`)와 Variable(`MSSTORE_PRODUCT_ID`)을 설정하면 정식 태그 push마다 `msstore-cli`로 자동 제출됩니다.
- MSIX 실행 시 `GetCurrentPackageFullName`으로 자동 감지해 앱 내 GitHub 업데이트 확인을 숨기고, 로그인 자동 실행은 Windows `StartupTask`로 동작합니다. 개인정보 안내는 [개인정보처리방침](PRIVACY.md)을 참고하세요.

## 라이선스

[MIT](LICENSE).
번들된 PaddleOCR/RapidOCR ONNX 모델, 공식 Microsoft ONNX Runtime(MIT), `rapidocr-core` · `xcap` · `cpal` · `ort` · `rxing` · `rqrr` · Tauri · React 등 포함된 오픈소스 구성 요소는 MIT 또는 Apache-2.0 계열 라이선스를 따릅니다.
