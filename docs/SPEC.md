# GodseonSnap 기능 명세 및 핸드오프 문서

> 문서 상태: 1차(MVP) Phase 1~5 구현 및 Microsoft Store 정식 배포 완료 (정본)
> 작성일: 2026-12-01 (최종 갱신: 2026-12-10)
> 작업 위치: `/Users/pedro/Documents/workspace/afy0817/GodseonSnap`

---

## 1. 프로젝트 개요 및 확정 결정 사항

- **앱 이름**: `GodseonSnap`
- **컨셉**: Shottr 계열의 빠르고 가벼운 스틸 캡처 · 주석 · 인식(OCR · QR) 도구에 화면 녹화 기능을 결합한 크로스플랫폼 데스크톱 앱
- **형제 앱**: `GodseonClip`, `GodseonPDF`, `GodseonSync`, `GodseonDongle`

### 확정된 핵심 방향

| 항목 | 확정 내용 |
|---|---|
| 대상 OS | **macOS (Apple Silicon) · Windows (x64) · Linux(Ubuntu x64)** 3개 모두 1차부터 지원 (`ort-sys` prebuilt 제약으로 macOS는 Apple Silicon 전용) |
| 기술 스택 | **Tauri 2 (Rust) + React 19 + TypeScript + Vite** (`GodseonClip`과 스택 통일) |
| UI 스타일 | **컴팩트 다크 리본 툴바 + 우측 OCR/QR 인식 전용 패널** (편집 캔버스 중심, 가벼운 오버레이 UI) |
| 1차 구현 우선순위 | 1차(MVP) 전체 구현 후 2차 진행. **QR 코드 인식 · OCR · 화면 녹화**는 모두 1차에 포함 |
| 화면 녹화 범위 | 영역 지정 녹화, 전체 화면 녹화, 특정 창 녹화 / 출력 포맷 **MP4(H.264 · H.265/HEVC) · GIF · WebM** / 오디오 **시스템 오디오 · 마이크** 모두 포함 |
| OCR 엔진 | **3 OS 공통 로컬 ONNX (RapidOCR / PaddleOCR)** 로 통일 (한국어 · 영어 지원, 모델 약 28.8MB **앱 설치 파일에 기본 번들 · Git 직접 포함**, 완전 오프라인) |
| FFmpeg 조달 | **`GodseonClip`과 동일하게 미번들 · 사용자 설치본 자동 탐색 + 설정 경로 지정 + 설치 안내** (MIT 라이선스 유지, FFmpeg 없으면 녹화 시에만 설치 안내) |
| 녹화 완료 후 동작 | **즉시 기본 폴더에 저장 + 우하단 토스트 알림** (폴더 열기 · 경로 복사 버튼 제공) |
| Linux 세션 지원 | **X11 풀 기능 + Wayland 포털(`xdg-desktop-portal`) 폴백** (Wayland 보안 제약은 UI · 문서에 명시) |

---

## 2. 1차 (MVP) 기능 명세

### 2-1. 스틸 캡처 (Still Capture)

- **영역 캡처**
  - 캡처 시작 시 화면 정지, 드래그 완료 시 즉시 캡처 및 자동 클립보드 복사
  - 커서 주변 픽셀 돋보기 및 확대(4×~16× 줌)
  - 방향키 1px 커서 이동, `Shift` 정사각형 비율 고정, `C`/`Shift+C` HEX/RGB 복사
  - 선택 영역 크기(W × H) 실시간 표시
- **특정 창 캡처**
  - 마우스 커서 아래 앱 창 경계 자동 감지 및 하이라이트
  - 창 그림자 포함/제외 옵션
- **전체 화면 캡처**
  - 커서가 위치한 단일 모니터 캡처
  - 다중 모니터 환경에서 전체 모니터 통합 캡처 선택
- **지연(타이머) 캡처**
  - 3초 · 5초 · 10초 카운트다운 후 캡처 (호버 메뉴 · 드롭다운 · 팝오버 캡처용)
- **직전 영역 다시 캡처**
  - 마지막으로 지정한 영역 좌표를 기억해 즉시 재캡처
- **클립보드 이미지 불러오기**
  - 클립보드에 들어 있는 이미지를 바로 편집 창으로 열기

### 2-2. 화면 녹화 (Screen Recording)

- **녹화 모드 3종**
  - **영역 지정 녹화**: 화면에서 사각형 영역을 드래그해 해당 영역만 녹화
  - **전체 화면 녹화**: 지정한 모니터 전체 녹화
  - **특정 창 녹화**: 선택한 앱 창 하나를 대상으로 녹화
- **출력 포맷 4종**
  - **MP4 (H.264)**: 일반 공유 · 범용 재생용
  - **MP4 (H.265 / HEVC)**: 하드웨어 인코더 자동 프로브(`hevc_videotoolbox` · `hevc_nvenc` · `hevc_qsv` · `hevc_amf` · `hevc_mf`) + `libx265` 폴백, Apple 호환 `hvc1` 태그 적용
  - **GIF**: 메신저 · 이슈 트래커 · 문서 삽입용 (프레임레이트 · 2-pass 팔레트 최적화)
  - **WebM**: 웹 · 경량 공유용
- **오디오 녹음**
  - 무음 / 시스템 오디오(스피커 출력, Windows WASAPI Loopback · Linux 모니터 소스 · macOS 가상 루프백) / 마이크 / 시스템 오디오 + 마이크 동시 녹음 선택
  - 입력 장치 선택 (마이크 여러 개 연결 시)
- **녹화 옵션**
  - FPS 선택 (MP4 · WebM: 30 · 60fps, GIF: 10 · 15fps)
  - 마우스 커서 표시/숨김
- **녹화 중 UI 및 제어**
  - 녹화 영역 외곽 테두리 표시 (녹화 영상 자체에는 미포함)
  - 상단 메뉴바/트레이 아이콘 빨간색 깜빡임(일시정지 시 주황색 고정), 트레이 아이콘 클릭 시 즉시 녹화 중단 · 저장
  - 글로벌 단축키로 녹화 시작 · 일시정지/재개(녹화 단축키 재입력) · 정지

### 2-3. 주석 · 이미지 편집 (Annotation & Edit)

- **도형 · 선**: 화살표, 직선, 사각형, 타원, 프리핸드 펜, 형광펜
- **텍스트**: 한글 폰트 지원, 글자 크기 · 글자색 · 외곽선 · 배경색 조절
- **순번 카운터**: 클릭할 때마다 `1`, `2`, `3` 원형 번호 배지 자동 증가
- **민감 정보 가리기**: 모자이크(픽셀화), 가우시안 블러
- **개체 조작**: 그려진 주석 다시 선택 · 이동 · 크기 변경 · 색상/굵기 변경 · 삭제, Undo / Redo
- **이미지 변환**: 자르기(Crop), 리사이즈, 90도 시계/반시계 회전, 캔버스 확장

### 2-4. 화면 유틸리티 · 인식 (Utilities, OCR, QR)

- **화면 핀 고정 (Pin)**
  - 캡처 이미지를 모든 창 위에 항상 띄워두기(Always-on-top)
  - 스크롤/드래그로 크기 조절, 투명도 조절, 우클릭 메뉴(복사 · 저장 · 닫기)
- **컬러 피커 (스포이드)**
  - 픽셀 확대 뷰에서 커서 위치 색상 미리보기
  - HEX · RGB 코드 원클릭 복사
- **텍스트 인식 (OCR)**
  - 3 OS 공통 로컬 ONNX 엔진(RapidOCR / PaddleOCR, Apache-2.0) + Rust ONNX Runtime(`rapidocr-core` / `ort`, MIT/Apache-2.0)
  - 한국어 · 영어 인식 지원, 오프라인 동작
  - 편집기 우측 전용 인식 패널에서 이미지 전체 또는 드래그 영역 텍스트 추출 및 편집 · 복사
- **QR 코드 인식**
  - macOS `Vision.framework` + 크로스플랫폼 `rxing` + `rqrr` 3중 오프라인 디코더와 파인더 ROI 2단계 복구로 다중 · 로고 · 도트 · 컬러 QR 대응
  - 캡처 직후 백그라운드 자동 감지 + 편집기 우측 패널에서 수동 재스캔
  - 캔버스 `#1`/`#2` 위치 마커 오버레이(토글 가능), 카드별 복사/브라우저 열기, 일괄 복사 지원

### 2-5. 저장 · 공유 · 시스템 (Export & Workflow)

- **클립보드 복사 · 자동 저장**: 캡처 후 동작 설정(클립보드 복사 · 파일로 저장 · 편집창 띄우기) 및 편집 이미지 복사
- **파일 저장**: PNG · JPEG · WebP, 기본 저장 폴더 지정, 파일명 템플릿(날짜 · 시간 · 밀리초 `{ms}` · 앱 이름 · 순번, 기본 `GodseonSnap_{date}_{time}_{ms}`)
- **드래그 앤 드롭 전달**: 편집기에서 메신저 · 브라우저 · 문서 에디터로 이미지 바로 끌어다 놓기
- **글로벌 단축키**: 영역 캡처, 창 캡처, 전체 캡처, 지연 캡처, 직전 영역 재캡처, 영역 녹화(/일시정지), 전체 녹화(/일시정지), 창 녹화(/일시정지), 녹화 정지 단축키 커스터마이징
- **URL 스킴 (`godseonsnap://`)**: Raycast · Alfred · 단축어 · 스크립트에서 `capture/*`, `record/*`, `clipboard`, `open`, `settings` 액션 호출 (`tauri-plugin-deep-link` + 단일 인스턴스 전달 + Windows MSIX `AppxManifest.xml` 프로토콜 등록)
- **macOS 화면 기록 권한 자동 요청**: 앱 시작 시 미허용 상태면 `CGRequestScreenCaptureAccess` 자동 호출, 상단 경고 배너의 `권한 요청` 버튼으로 재요청 및 시스템 설정(`Privacy_ScreenCapture`) 바로 열기, 창 포커스 시 권한 자동 재확인
- **트레이 / 메뉴바 상주**: 백그라운드 상주(창 닫기 및 macOS `Cmd+Q` 시 트레이/메뉴바 숨김 고정, 완전 종료는 트레이 `종료` · `Cmd+Option+Q`), 로그인 시 백그라운드 자동 실행(`--background`, 직접 실행 시 메인 창 표시), 상단 알림(설정 저장 · 새 버전 · 에러 · macOS 권한 · Wayland)은 화면 크기를 밀지 않는 앱 위 플로팅 토스트로 표시

### 2-6. `Godseon*` 형제 앱 공통 규격

- **다국어 UI**: 한국어 / English 전환
- **업데이트 확인 1단계** (기준 구현: `GodseonClip`):
  - macOS · Linux: GitHub `releases/latest` 단일 요청 (앱 버전 · 화면 언어 미전송), 설정에서 끄기, 특정 버전 건너뛰기, 다운로드는 브라우저로 열기
  - Windows Microsoft Store(MSIX) 실행 시: `GetCurrentPackageFullName`으로 감지해 앱 내 GitHub 업데이트 확인 · 알림 · 설정 UI를 전부 숨김 (Microsoft Store가 업데이트 관리)
- **문서 · 서명 · 배포**:
  - `PRIVACY.md` (한국어 · 영어), `README.md` · `README.en.md`
  - Windows: [Microsoft Store](https://apps.microsoft.com/detail/9MT461H9HCDL) MSIX 단독 배포 (`Product ID=9MT461H9HCDL`, 공식 MIT Microsoft ONNX Runtime 1.32.0 동봉, 정식 태그 push 시 GitHub Actions에서 `msstore-cli`로 자동 제출)
  - macOS: Apple Silicon 전용, 10년 유효 고정 자체 서명(미공증, GitHub Secrets 미설정 시 ad-hoc 폴백)
  - Linux: Ubuntu 24.04 x64 `.deb` · `.AppImage`
- **저장소 설정**:
  - 커밋 attribution 끄기: `.claude/settings.json` (`{"attribution": {"commit": "", "pr": "", "sessionUrl": false}}`), `.gitignore`에 `.claude/*` + `!.claude/settings.json`
  - GitHub 개인 계정: `afy0817` (`~/Documents/workspace/afy0817/` 하위는 `~/.gitconfig-afy0817` 자동 적용, `gh` CLI 호출 시 `GH_TOKEN=$(gh auth token --hostname github.com --user afy0817)` 사용)

---

## 3. 2차 (추후) 및 선택 기능

### 2차 기능 (보류 · 진행 안 함)

- **스크롤 캡처**: 긴 웹페이지 · 문서 · 채팅 자동 스크롤 및 이미지 이어붙이기
- **최근 캡처 히스토리**: 직전 캡처 N개 보관, 주석이 편집 가능한 상태로 복원
- **스포트라이트**: 선택한 영역만 밝게 남기고 바깥을 어둡게 처리
- **오브젝트 지우개**: 주변 배경색으로 자연스럽게 덮어 지우기
- **배경 꾸미기**: 그라데이션/단색 패딩, 둥근 모서리, 드롭 섀도우
- **픽셀 자 (Screen Ruler)**: 방향키로 UI 요소 간 거리(px) 측정 및 이미지에 치수 각인
- **설정 내보내기 / 불러오기**: JSON으로 단축키 · 저장 경로 · 프리셋 백업/복원

### 선택 기능 (필요 시 검토)

- ~~**URL 스킴**~~ (구현 완료: `godseonsnap://`) / CLI 호출
- **클라우드 / S3 업로드**: 캡처/녹화 직후 외부 스토리지 업로드 후 링크 복사
- **`GodseonClip` 연동**: 녹화 완료된 영상 파일을 버튼 하나로 `GodseonClip`에 열어 구간 제거 · 코덱 변환

---

## 4. OS별 아키텍처 전략 및 주의사항

새 세션에서 설계 · 구현 시 아래 OS별 기술 분기와 제약 사항을 먼저 반영한다.

### 4-1. 화면 캡처 · 특정 창 캡처 · 화면 녹화

| 플랫폼 | 캡처 / 녹화 백엔드 | 오디오 캡처 | 주요 주의사항 |
|---|---|---|---|
| macOS | `xcap` (`ScreenCaptureKit` / CoreGraphics) | 가상 루프백 입력 장치(BlackHole 2ch 등) + CoreAudio 마이크 (`cpal`) | 화면 기록 권한(Screen Recording) · 마이크 권한 안내 UI 필요. `GodseonClip`처럼 `panic = "abort"` 금지(WebKit Objective-C 예외 언와인드 이슈). `ort-sys` prebuilt 제약으로 Apple Silicon(`aarch64-apple-darwin`) 전용 배포 |
| Windows | `xcap` (`wgc` — `Windows.Graphics.Capture`, Windows 10 1903+) | WASAPI Loopback(`cpal` `default_output_device` + `default_output_config` → `build_input_stream`) + WASAPI 마이크 | DPI 스케일링(Per-Monitor V2) 좌표 보정. Microsoft Store(MSIX) 단독 배포(공식 MIT ONNX Runtime 1.32.0 동봉, `StartupTask` 자동 실행, `godseonsnap://` 프로토콜) |
| Linux (Ubuntu) | `xcap` (X11: XCB / Wayland: `ashpd` `xdg-desktop-portal` + PipeWire) | PipeWire / PulseAudio 모니터 소스(시스템) + 입력 소스(마이크) | **Wayland 제약 명시 필요**: Wayland에서는 보안 모델상 앱이 직접 화면 전체를 정지시키거나 임의 글로벌 단축키 등록, 임의 창 좌표 조회, 항상 위(Pin) 창 배치를 할 수 없음. X11은 풀 기능, Wayland는 `xdg-desktop-portal` 기반 폴백 |

### 4-2. 녹화 인코딩 (MP4 · GIF · WebM)

- 네 포맷(MP4 H.264, MP4 H.265/HEVC + `hvc1`, GIF 팔레트 2-pass, WebM VP9/VP8)을 3 OS에서 동일하게 뽑기 위해 **FFmpeg** 기반 파이프라인을 사용한다.
- **조달 방식 확정**: `GodseonClip`과 동일하게 FFmpeg를 동봉하지 않는다. 설정 경로 → `PATH` → OS별 기본 설치 경로(Homebrew · WinGet · Scoop · Chocolatey · `/usr/bin` · `/snap/bin`) 순으로 자동 탐색하고, 미설치 시 스틸 캡처 · OCR · QR은 그대로 동작하며 녹화 시도 시 설치 안내를 표시한다.
- 실시간 프레임 캡처 → FFmpeg stdin 파이프(오디오 선택 시 임시 WAV 녹음 후 mux, GIF는 임시 MP4 녹화 후 2-pass 팔레트 변환) 구조로 구현한다.

### 4-3. 로컬 ONNX OCR (RapidOCR / PaddleOCR)

- 라이선스 확인: PaddleOCR / RapidOCR (Apache-2.0), `ort` (MIT / Apache-2.0) — 상업적 이용 가능.
- 한국어 + 영어 동시 인식을 위해 PP-OCRv4 `det.onnx` + `rec_korean.onnx` + `dict_korean.txt` 조합을 사용한다.
- **배포 방식 확정**: 모델 파일(약 28.8MB)은 Git에 직접 포함하고 앱 설치 파일에 기본 번들한다. 완전 오프라인으로 동작하며 `PRIVACY.md`의 네트워크 요청은 업데이트 확인 단일 요청만 유지한다.

### 4-4. QR 코드 인식

- macOS `Vision.framework` + 크로스플랫폼 `rxing` + `rqrr` 3중 오프라인 디코더와 파인더 ROI 2단계 복구 파이프라인을 사용한다 (외부 네트워크 불필요).
- 고해상도(HiDPI / Retina), 투명 배경 PNG, 다중 · 로고 · 도트 · 컬러 QR 인식률을 확보하기 위해 배경 평탄화 · 다운스케일 · 대비 보정 · 십자형 팽창 · 오버랩 타일 스캔을 수행한다.

---

## 5. 확정 사항 및 구현 마일스톤

1. **세부 설계 확정 완료 (2026-12-01, 2026-12-02 배포 전 보완)**
   - ONNX OCR 모델: Git 직접 포함 및 앱 설치 파일에 기본 번들 (오프라인 완전 독립, `PRIVACY.md` 네트워크 항목 유지)
   - FFmpeg 조달: `GodseonClip`과 동일하게 미번들 · 자동 탐색 + 설치 안내 (MIT 라이선스 유지)
   - 녹화 완료 후 기본 동작: 즉시 기본 폴더 저장 + 우하단 토스트 알림 (폴더 열기 · 경로 복사)
   - Linux 환경: X11 풀 기능 + Wayland `xdg-desktop-portal` 폴백 (Wayland 제약은 UI · 문서 명시)
2. **프로젝트 초기화**
   - `git init`, `.gitignore` (`.claude/*` + `!.claude/settings.json`), `.claude/settings.json`, `LICENSE`
   - Tauri 2 + React 19 + TypeScript + Vite 스캐폴딩 (`GodseonClip` 구조 참고)
3. **구현 마일스톤**
   - **Phase 1 (뼈대 · 스틸 캡처)**: 트레이 상주, 글로벌 단축키, 멀티모니터 영역 · 창 · 전체 · 지연 · 직전 영역 캡처 오버레이(돋보기 · 줌 · 방향키 1px 커서 이동 · 드래그 즉시 캡처 · 자동 클립보드 복사)
   - **Phase 2 (편집기 · 저장 · 핀)**: 리본 툴바 + 고정 속성줄 편집기, 도형 · 선 · 텍스트 · 카운터 · 모자이크 · 블러 · 자르기 · 리사이즈 · 회전 · 캔버스 확장, 클립보드 복사 · 파일 저장 · 드래그 앤 드롭 · 핀 고정 · 컬러 피커
   - **Phase 3 (OCR · QR)**: 로컬 ONNX OCR(한국어 · 영어) 및 다중 QR 코드 디코더 연동 (편집기 우측 전용 패널 · 캡처 직후 자동 QR 감지 · 위치 마커)
   - **Phase 4 (화면 녹화)**: 영역 · 전체 · 특정 창 녹화, 시스템 오디오 · 마이크 캡처, MP4(H.264 · H.265/HEVC) · GIF · WebM 인코딩, 녹화 영역 테두리 및 트레이 아이콘 깜빡임 · 클릭 중단
   - **Phase 5 (마무리 · 배포)**: 전체 UI 한국어/English i18n, 업데이트 확인 1단계(MSIX 숨김 분기 포함), `PRIVACY.md` · `README.md`, 3 OS 빌드(macOS Apple Silicon 고정 자체 서명 · Windows x64 Microsoft Store MSIX 자동 제출 · Linux Ubuntu 24.04 x64) 릴리즈 워크플로우
