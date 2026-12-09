# Godseon Snap 개인정보처리방침

시행일: 2026-12-09

Godseon Snap은 화면 캡처 · 주석 편집 · 로컬 OCR(한국어 · 영어) · QR 코드 인식 · 화면 녹화(MP4 · GIF · WebM)를 수행하는 크로스플랫폼 데스크톱 프로그램입니다.

## 네트워크로 보내는 정보

- Godseon Snap은 **캡처 이미지 · 녹화 영상 · OCR 텍스트 · QR 코드 내용 · 사용 정보를 네트워크로 보내지 않습니다.**
- OCR 텍스트 인식(번들된 PaddleOCR/RapidOCR ONNX 모델)과 QR 코드 디코딩은 모두 사용자 컴퓨터 안에서 완전히 오프라인으로 처리됩니다.
- 화면 녹화 인코딩은 사용자 컴퓨터에 설치된 FFmpeg로만 처리되며, 개발자나 외부 서버로 전송되지 않습니다.
- 사용 통계, 광고, 분석 · 추적 도구, 자동 오류 보고 전송이 없습니다.
- **업데이트 확인 (macOS · Linux):** 앱을 켤 때 GitHub(`api.github.com`)에 이 저장소의 최신 릴리즈 정보를 한 번 묻습니다 (설정 화면의 ‘지금 확인’을 누를 때도). Windows(Microsoft Store · MSIX) 배포본은 업데이트를 Microsoft Store가 관리하므로 GitHub으로 요청을 보내지 않습니다. 보내는 것은 그 요청 하나뿐이고 — 인터넷 요청에 늘 따라가는 IP 주소 등은 GitHub이 받습니다 — 앱 버전 · 화면 언어 · 파일 · 사용 정보는 넣지 않습니다. 설정 화면의 ‘켤 때 새 버전 확인’을 끄면 켤 때는 묻지 않습니다. 새 버전의 ‘받기’ · ‘릴리즈 노트’는 누를 때만 기본 브라우저로 GitHub 페이지를 엽니다.
- 설정 화면의 FFmpeg 다운로드 안내 링크와 QR 코드 결과의 ‘브라우저로 열기’는 사용자가 직접 누를 때만 기본 브라우저로 열립니다.

## 컴퓨터에 저장하는 정보

- 설정(언어, 단축키, 기본 저장 폴더, 파일명 템플릿, 포맷 · 녹화 옵션, FFmpeg 경로, 직전 캡처 영역 좌표, 업데이트 확인 여부 · 건너뛴 버전)은 그 컴퓨터의 앱 설정 폴더 `settings.json`에만 저장됩니다.
- 드래그 앤 드롭 전달용 임시 PNG와 녹화 중 임시 영상 · 오디오 파일은 그 컴퓨터의 앱 캐시 폴더에만 만들어지며, 녹화가 끝나거나 취소되면 임시 파일은 삭제됩니다.
- 최종 캡처 이미지와 녹화 영상은 사용자가 고른 폴더(기본: `Pictures/GodseonSnap`)에만 저장됩니다.

## 바뀌는 경우

이 문서가 바뀌면 이 저장소의 `PRIVACY.md`를 고치고 시행일을 바꿉니다.

## 문의

GitHub 저장소의 Issues로 문의하세요.

---

## Privacy Policy (English)

Effective: 2026-12-09

Godseon Snap is a cross-platform desktop application for screen capture, image annotation, offline OCR (Korean and English), QR code decoding, and screen recording (MP4, GIF, WebM).

- **No screenshots, recordings, OCR text, QR contents, or usage telemetry are sent over the network.**
- OCR (using bundled PaddleOCR/RapidOCR ONNX models) and QR code decoding run completely offline on your computer.
- Screen recording encoding runs locally using the FFmpeg installed on your computer and is never uploaded to the developer or any third-party server.
- There are no analytics, ads, trackers, or automatic crash reporting.
- **Update check (macOS & Linux):** when the app starts it sends one request to GitHub (`api.github.com`) for this repository's latest release (and when you click Check now in Settings). The Windows (Microsoft Store / MSIX) build does not send update requests to GitHub because Microsoft Store manages updates. That single request carries no app version, display language, files, or usage data (GitHub receives standard HTTP metadata such as IP address). You can disable automatic checks at start in Settings. Clicking Download or Release notes opens GitHub in your default browser only when clicked.
- The FFmpeg download link in Settings and "Open in browser" for QR URLs open your default browser only when you click them.
- Settings (language, shortcuts, save folder, filename template, recording options, FFmpeg path, last capture region, update check preference, and skipped version) are stored locally in `settings.json` inside your app config folder. Temporary drag-and-drop PNGs and in-progress recording files stay in the local app cache folder and temporary recording files are deleted when recording finishes or is cancelled.
- **Contact:** GitHub Issues of this repository.
