import type { LanguagePreference } from "./types.ts";

export type EffectiveLocale = "ko" | "en";

export function resolveLocale(pref: LanguagePreference, systemLocale: string): EffectiveLocale {
  if (pref === "ko") return "ko";
  if (pref === "en") return "en";
  return systemLocale.trim().toLowerCase().startsWith("ko") ? "ko" : "en";
}

export interface UiMessages {
  header: {
    region: string;
    window: string;
    currentMonitor: string;
    allMonitors: string;
    lastRegion: string;
    clipboard: string;
    settings: string;
    about: string;
    home: string;
    homeTitle: string;
    homeAria: string;
    captureSection: string;
    captureSectionSub: string;
  };
  subbar: {
    delay: string;
    seconds: (n: number) => string;
    targetRegion: string;
    targetWindow: string;
    targetCurrentMonitor: string;
    targetAllMonitors: string;
    startTimer: string;
    record: string;
    recordRegion: string;
    recordFullscreen: string;
    recordWindow: string;
  };
  banners: {
    macosPermission: string;
    requestPermission: string;
    restartApp: string;
    waylandNotice: string;
    emptyHint: string;
    unassigned: string;
    settingsSaved: string;
    captureDone: (w: number, h: number, copied: boolean, savedPath?: string | null) => string;
    clipboardLoaded: (w: number, h: number) => string;
    recordingSaved: (path: string) => string;
  };
  overlay: {
    region: string;
    window: string;
    recordRegion: string;
    recordWindow: string;
    shadow: string;
    cancel: string;
    cancelTitle: string;
    hintRecordRegion: string;
    hintRecordWindow: string;
    hintWindow: string;
    hintRegion: string;
  };
  countdown: {
    waiting: string;
    cancelEsc: string;
  };
  pin: {
    opacityToast: (pct: number) => string;
    copiedToast: string;
    savedToast: string;
    closeTitle: string;
    copyToClipboard: string;
    saveToFile: string;
    closePin: string;
  };
  toast: {
    loading: string;
    savedTitle: string;
    close: string;
    openFolder: string;
    copyPath: string;
    copied: string;
  };
  transform: {
    resizeTitle: string;
    widthPx: string;
    heightPx: string;
    lockRatio: string;
    expandTitle: string;
    topPx: string;
    rightPx: string;
    bottomPx: string;
    leftPx: string;
    background: string;
    solid: string;
    transparent: string;
    cancel: string;
    apply: string;
  };
  editor: {
    copiedClipboard: string;
    savedPath: (path: string) => string;
    pinned: string;
    ocrRunning: string;
    ocrDone: (lines: number) => string;
    ocrEmpty: string;
    qrFound: (count: number) => string;
    qrNotFound: string;
    colorCopied: (value: string) => string;
    textPlaceholder: string;
    inspectAria: string;
    qrTitle: string;
    qrMarkersTitle: string;
    qrMarkers: string;
    qrScan: string;
    clear: string;
    qrKindText: string;
    qrCopiedOne: (num: number) => string;
    copy: string;
    open: string;
    qrEmpty: string;
    qrCopiedAll: (count: number) => string;
    copyAll: string;
    copyAllCount: (count: number) => string;
    ocrTitle: string;
    ocrLinesCount: (lines: number) => string;
    ocrIdle: string;
    ocrRegion: string;
    ocrFull: string;
    ocrPlaceholder: string;
    ocrCopied: string;
    copyText: string;
    annotationCount: (count: number) => string;
  };
  toolbar: {
    groupTools: string;
    groupShapes: string;
    groupImage: string;
    groupRecognize: string;
    groupExport: string;
    pen: string;
    penDesc: string;
    highlighter: string;
    highlighterDesc: string;
    arrow: string;
    arrowDesc: string;
    line: string;
    lineDesc: string;
    rect: string;
    rectDesc: string;
    ellipse: string;
    ellipseDesc: string;
    mosaic: string;
    mosaicDesc: string;
    blur: string;
    blurDesc: string;
    select: string;
    selectTitle: string;
    selectDesc: string;
    drawTitle: string;
    drawDesc: string;
    text: string;
    textDesc: string;
    counter: string;
    counterTitle: string;
    counterDesc: string;
    redactTitle: string;
    redactDesc: string;
    eyedropper: string;
    eyedropperTitle: string;
    eyedropperDesc: string;
    shapesTitle: string;
    shapesDesc: string;
    undo: string;
    undoTitle: string;
    undoDesc: string;
    redo: string;
    redoTitle: string;
    redoDesc: string;
    crop: string;
    cropTitle: string;
    cropDesc: string;
    transform: string;
    transformTitle: string;
    transformDesc: string;
    ocrTitle: string;
    ocrDesc: string;
    qrTitle: string;
    qrDesc: string;
    drag: string;
    dragTitle: string;
    dragDesc: string;
    pin: string;
    pinTitle: string;
    pinDesc: string;
    copy: string;
    copyTitle: string;
    copyDesc: string;
    save: string;
    saveTitle: string;
    saveDesc: string;
    rotateCcw: string;
    rotateCcwDesc: string;
    rotateCw: string;
    rotateCwDesc: string;
    resize: string;
    resizeDesc: string;
    expand: string;
    expandDesc: string;
    ocrRegion: string;
    ocrRegionDesc: string;
    ocrFull: string;
    ocrFullDesc: string;
    quickSave: string;
    quickSaveDesc: (shortcut: string) => string;
    saveAs: string;
    saveAsDesc: string;
    propColor: string;
    propStroke: string;
    propSize: string;
    propBlock: string;
    propBlur: string;
    propOutline: string;
    propBg: string;
    propBgNone: string;
    propBgSolid: string;
    applyCrop: string;
    cancel: string;
    ocrRegionHint: string;
    propFormat: string;
    copyHex: string;
    copyRgb: string;
    delete: string;
    deleteTitle: string;
    deleteDesc: string;
  };
  settings: {
    title: string;
    close: string;
    save: string;
    saving: string;
    sectionGeneral: string;
    languageLabel: string;
    langAuto: string;
    langKo: string;
    langEn: string;
    autostart: string;
    autostartHint: string;
    trayResidentHint: string;
    sectionUpdate: string;
    checkNow: string;
    checking: string;
    checkOnStart: string;
    currentVersion: (v: string) => string;
    latestVersion: (v: string) => string;
    updateAvailable: (v: string) => string;
    updateFailed: (detail: string) => string;
    notChecked: string;
    download: string;
    releaseNotes: string;
    skipVersion: string;
    unskipVersion: string;
    skippedTag: string;
    sectionRecording: string;
    ffmpegFound: (ver: string, path: string) => string;
    ffmpegMissing: string;
    ffmpegDownloadPage: string;
    ffmpegPlaceholder: string;
    browse: string;
    recordFormat: string;
    mp4Codec: string;
    h265EncoderHint: (encoder: string) => string;
    h265Unavailable: string;
    videoFps: string;
    gifFps: string;
    audioMode: string;
    audioNone: string;
    audioSystem: string;
    audioMic: string;
    audioBoth: string;
    micDevice: string;
    defaultMic: string;
    showCursor: string;
    sectionSave: string;
    defaultFolderHint: string;
    chooseFolder: string;
    filenameTemplate: string;
    stillFormat: string;
    jpegQuality: (q: number) => string;
    sectionCapture: string;
    afterCaptureLabel: string;
    copyAfterCapture: string;
    saveAfterCapture: string;
    saveAfterCaptureHint: (dir: string) => string;
    openEditorAfterCapture: string;
    includeShadow: string;
    defaultDelay: string;
    sectionShortcuts: string;
    shortcutPlaceholder: string;
  };
  shortcuts: {
    region: string;
    window: string;
    fullscreen: string;
    delayed: string;
    lastRegion: string;
    recordRegion: string;
    recordFullscreen: string;
    recordWindow: string;
    recordStop: string;
  };
  about: {
    title: string;
    close: string;
    subtitle: string;
    developer: string;
    developerName: string;
    copyright: string;
    copyrightText: string;
    license: string;
    licenseName: string;
    privacy: string;
    privacyText: string;
    ocrStack: string;
    ffmpegStack: string;
    repo: string;
    releases: string;
    issues: string;
    privacyLink: string;
  };
}

export const MESSAGES: Record<EffectiveLocale, UiMessages> = {
  ko: {
    header: {
      region: "영역",
      window: "창",
      currentMonitor: "현재 모니터",
      allMonitors: "전체 모니터",
      lastRegion: "직전 영역",
      clipboard: "클립보드",
      settings: "설정",
      about: "앱 정보",
      home: "홈",
      homeTitle: "홈 화면으로 돌아가기",
      homeAria: "홈 화면",
      captureSection: "캡처",
      captureSectionSub: "Capture",
    },
    subbar: {
      delay: "지연",
      seconds: (n) => `${n}초`,
      targetRegion: "영역",
      targetWindow: "특정 창",
      targetCurrentMonitor: "현재 모니터",
      targetAllMonitors: "전체 모니터",
      startTimer: "타이머",
      record: "녹화",
      recordRegion: "영역 녹화",
      recordFullscreen: "전체 녹화",
      recordWindow: "창 녹화",
    },
    banners: {
      macosPermission:
        "macOS 화면 기록 권한이 필요해요. 업데이트 후 이미 켜져 있어도 안 되면 목록에서 '-'로 제거 후 다시 추가하고 앱을 재시작해 주세요.",
      requestPermission: "권한 설정 열기",
      restartApp: "앱 재시작",
      waylandNotice:
        "Wayland 세션에서는 보안 모델상 앱 전역 단축키와 임의 창 좌표 감지가 제한되며, 캡처는 xdg-desktop-portal 폴백으로 동작해요.",
      emptyHint: "캡처·녹화 모드를 선택하거나 글로벌 단축키를 눌러 시작해 주세요.",
      unassigned: "미지정",
      settingsSaved: "설정을 저장했어요.",
      captureDone: (w, h, copied, savedPath) => {
        const parts = [`캡처를 완료했어요 (${w} × ${h})`];
        if (copied) parts.push("클립보드에 복사됨");
        if (savedPath) parts.push(`저장됨: ${savedPath}`);
        return parts.join(" · ");
      },
      clipboardLoaded: (w, h) => `클립보드 이미지를 열었어요 (${w} × ${h})`,
      recordingSaved: (path) => `녹화 저장을 완료했어요: ${path}`,
    },
    overlay: {
      region: "영역",
      window: "창",
      recordRegion: "영역 녹화",
      recordWindow: "창 녹화",
      shadow: "그림자",
      cancel: "취소",
      cancelTitle: "취소 (Esc)",
      hintRecordRegion: "드래그로 녹화 영역 선택 → 즉시 녹화 시작 · Esc 취소",
      hintRecordWindow: "녹화할 창 클릭 → 창 녹화 시작 · Esc 취소",
      hintWindow: "창 클릭으로 캡처 · Space 모드 전환 · Esc 취소",
      hintRegion: "드래그로 바로 캡처 · Shift 정사각형 · 휠 줌 · C 색상 복사 · Esc 취소",
    },
    countdown: {
      waiting: "지연 캡처 대기",
      cancelEsc: "취소 (Esc)",
    },
    pin: {
      opacityToast: (pct) => `투명도 ${pct}%`,
      copiedToast: "복사했어요",
      savedToast: "저장했어요",
      closeTitle: "닫기 (Esc)",
      copyToClipboard: "클립보드 복사",
      saveToFile: "파일로 저장...",
      closePin: "핀 닫기",
    },
    toast: {
      loading: "녹화 저장 결과를 불러오고 있어요...",
      savedTitle: "녹화 저장 완료",
      close: "닫기",
      openFolder: "폴더 열기",
      copyPath: "경로 복사",
      copied: "복사됨",
    },
    transform: {
      resizeTitle: "이미지 리사이즈",
      widthPx: "가로 (px)",
      heightPx: "세로 (px)",
      lockRatio: "비율 고정",
      expandTitle: "캔버스 확장 (여백 추가)",
      topPx: "위 (px)",
      rightPx: "오른쪽 (px)",
      bottomPx: "아래 (px)",
      leftPx: "왼쪽 (px)",
      background: "배경",
      solid: "단색",
      transparent: "투명",
      cancel: "취소",
      apply: "적용",
    },
    editor: {
      copiedClipboard: "클립보드에 복사했어요.",
      savedPath: (path) => `저장을 완료했어요: ${path}`,
      pinned: "화면에 핀으로 고정했어요.",
      ocrRunning: "로컬 ONNX OCR 텍스트를 인식하고 있어요...",
      ocrDone: (lines) => `OCR을 완료했어요 (${lines}줄 추출)`,
      ocrEmpty: "인식된 텍스트가 없어요.",
      qrFound: (count) => `QR 코드를 인식했어요 (${count}개)`,
      qrNotFound: "이미지에서 QR 코드를 찾지 못했어요.",
      colorCopied: (value) => `색상 코드를 복사했어요: ${value}`,
      textPlaceholder: "텍스트 입력 (Ctrl/Cmd+Enter 완료)",
      inspectAria: "OCR 및 QR 인식 결과",
      qrTitle: "QR 코드",
      qrMarkersTitle: "캔버스에 QR 번호 위치 표시",
      qrMarkers: "위치",
      qrScan: "스캔",
      clear: "지우기",
      qrKindText: "텍스트",
      qrCopiedOne: (num) => `QR #${num} 내용을 복사했어요.`,
      copy: "복사",
      open: "열기",
      qrEmpty: "감지된 QR 코드가 없어요.",
      qrCopiedAll: (count) =>
        count > 1 ? `QR ${count}개 내용을 모두 복사했어요.` : "QR 내용을 클립보드에 복사했어요.",
      copyAll: "전체 복사",
      copyAllCount: (count) => `전체 복사 (${count})`,
      ocrTitle: "OCR 텍스트",
      ocrLinesCount: (lines) => `${lines}줄`,
      ocrIdle: "대기",
      ocrRegion: "영역",
      ocrFull: "전체",
      ocrPlaceholder: "OCR 전체 또는 영역을 실행하면 읽은 텍스트가 여기에 표시돼요.",
      ocrCopied: "OCR 텍스트를 클립보드에 복사했어요.",
      copyText: "텍스트 복사",
      annotationCount: (count) => `주석 ${count}개`,
    },
    toolbar: {
      groupTools: "도구",
      groupShapes: "도형",
      groupImage: "이미지",
      groupRecognize: "인식",
      groupExport: "내보내기",
      pen: "펜",
      penDesc: "자유롭게 선 그리기",
      highlighter: "형광펜",
      highlighterDesc: "반투명 강조선 그리기",
      arrow: "화살표",
      arrowDesc: "지시 화살표 그리기",
      line: "직선",
      lineDesc: "Shift로 수평·수직 고정",
      rect: "사각형",
      rectDesc: "Shift로 정사각형",
      ellipse: "타원",
      ellipseDesc: "Shift로 정원",
      mosaic: "모자이크",
      mosaicDesc: "픽셀 블록으로 가리기",
      blur: "블러",
      blurDesc: "부드럽게 흐려 가리기",
      select: "선택",
      selectTitle: "선택 · 이동",
      selectDesc: "주석을 선택해 이동·크기 조절",
      drawTitle: "그리기 도구",
      drawDesc: "펜 · 형광펜 선택",
      text: "텍스트",
      textDesc: "클릭한 위치에 글자 입력",
      counter: "순번",
      counterTitle: "번호 마커",
      counterDesc: "클릭할 때마다 1, 2, 3 순번 추가",
      redactTitle: "가리기 도구",
      redactDesc: "모자이크 · 블러 선택",
      eyedropper: "스포이드",
      eyedropperTitle: "색상 추출",
      eyedropperDesc: "클릭한 픽셀 HEX/RGB 복사",
      shapesTitle: "도형",
      shapesDesc: "화살표 · 직선 · 사각형 · 타원 선택",
      undo: "취소",
      undoTitle: "실행취소",
      undoDesc: "직전 편집 되돌리기",
      redo: "복구",
      redoTitle: "다시실행",
      redoDesc: "취소한 편집 다시 적용",
      crop: "자르기",
      cropTitle: "이미지 자르기",
      cropDesc: "영역 드래그 후 Enter 또는 적용",
      transform: "변환",
      transformTitle: "회전 · 크기",
      transformDesc: "90° 회전 · 리사이즈 · 캔버스 확장",
      ocrTitle: "OCR 텍스트 인식",
      ocrDesc: "영역 또는 전체 텍스트 추출",
      qrTitle: "QR 코드 스캔",
      qrDesc: "이미지 내 모든 QR 코드 인식",
      drag: "드래그",
      dragTitle: "드래그 전달",
      dragDesc: "끌어서 다른 앱에 이미지 놓기",
      pin: "핀",
      pinTitle: "화면 핀 고정",
      pinDesc: "항상 위 창으로 화면에 띄우기",
      copy: "복사",
      copyTitle: "클립보드 복사",
      copyDesc: "편집 결과를 클립보드에 복사",
      save: "저장",
      saveTitle: "저장",
      saveDesc: "빠른 저장 또는 다른 이름으로 저장",
      rotateCcw: "좌 90° 회전",
      rotateCcwDesc: "반시계 방향 90도 회전",
      rotateCw: "우 90° 회전",
      rotateCwDesc: "시계 방향 90도 회전",
      resize: "리사이즈",
      resizeDesc: "가로·세로 픽셀 크기 변경",
      expand: "캔버스 확장",
      expandDesc: "상·하·좌·우 여백 추가",
      ocrRegion: "OCR 영역 인식",
      ocrRegionDesc: "드래그한 범위의 텍스트만 추출",
      ocrFull: "OCR 전체 인식",
      ocrFullDesc: "이미지 전체에서 텍스트 추출",
      quickSave: "빠른 저장",
      quickSaveDesc: (shortcut) => `기본 폴더에 즉시 저장 (${shortcut})`,
      saveAs: "다른 이름으로 저장",
      saveAsDesc: "경로와 포맷(PNG/JPEG/WebP) 선택",
      propColor: "색상",
      propStroke: "굵기",
      propSize: "크기",
      propBlock: "블록",
      propBlur: "강도",
      propOutline: "외곽선",
      propBg: "배경",
      propBgNone: "없음",
      propBgSolid: "단색",
      applyCrop: "자르기 적용",
      cancel: "취소",
      ocrRegionHint: "텍스트 영역을 드래그하면 우측 칸에 추출돼요.",
      propFormat: "포맷",
      copyHex: "HEX 복사",
      copyRgb: "RGB 복사",
      delete: "삭제",
      deleteTitle: "선택 주석 삭제",
      deleteDesc: "선택된 주석을 제거",
    },
    settings: {
      title: "설정",
      close: "닫기",
      save: "설정 저장",
      saving: "저장 중...",
      sectionGeneral: "일반",
      languageLabel: "표시 언어",
      langAuto: "시스템 자동",
      langKo: "한국어",
      langEn: "English",
      autostart: "로그인 시 자동 실행",
      autostartHint: "OS 로그인 시 트레이·메뉴바 백그라운드로 자동 시작해요. 변경 시 바로 적용돼요.",
      trayResidentHint:
        "창을 닫아도 트레이·메뉴바에 상주하며, 완전 종료는 트레이 메뉴에서 할 수 있어요.",
      sectionUpdate: "앱 업데이트",
      checkNow: "지금 확인",
      checking: "확인 중...",
      checkOnStart: "앱 실행 시 새 버전 확인 (GitHub 단일 요청)",
      currentVersion: (v) => `현재 버전 v${v}`,
      latestVersion: (v) => `최신 버전이에요 (v${v})`,
      updateAvailable: (v) => `새 버전 v${v}이 나왔어요`,
      updateFailed: (detail) => `업데이트를 확인하지 못했어요: ${detail}`,
      notChecked: "아직 확인하지 않았어요.",
      download: "다운로드",
      releaseNotes: "릴리즈 노트",
      skipVersion: "이 버전 건너뛰기",
      unskipVersion: "건너뛰기 해제",
      skippedTag: "건너뜀",
      sectionRecording: "화면 녹화 · FFmpeg",
      ffmpegFound: (ver, path) => `FFmpeg ${ver} 감지됨 (${path})`,
      ffmpegMissing:
        "FFmpeg가 감지되지 않았어요. 녹화 기능을 사용하려면 FFmpeg를 설치하거나 경로를 지정해 주세요.",
      ffmpegDownloadPage: "FFmpeg 다운로드 페이지",
      ffmpegPlaceholder: "자동 탐색 (직접 경로 지정 가능)",
      browse: "찾기",
      recordFormat: "녹화 포맷",
      mp4Codec: "MP4 코덱",
      h265EncoderHint: (encoder) =>
        `H.265 인코더: ${encoder} · 용량은 작지만 Firefox·구형 플레이어에서는 재생이 제한될 수 있어요.`,
      h265Unavailable: "현재 FFmpeg에서 사용 가능한 H.265 인코더가 없어요.",
      videoFps: "영상 FPS",
      gifFps: "GIF FPS",
      audioMode: "오디오 녹음",
      audioNone: "무음",
      audioSystem: "시스템 오디오",
      audioMic: "마이크",
      audioBoth: "시스템 오디오 + 마이크",
      micDevice: "마이크 입력 장치",
      defaultMic: "시스템 기본 마이크",
      showCursor: "녹화 영상에 마우스 커서 표시",
      sectionSave: "파일 저장",
      defaultFolderHint: "기본 폴더 (Pictures/GodseonSnap)",
      chooseFolder: "폴더 선택",
      filenameTemplate: "파일명 템플릿 ({date} {time} {ms} {app} {seq})",
      stillFormat: "스틸 기본 포맷",
      jpegQuality: (q) => `JPEG 품질 (${q})`,
      sectionCapture: "캡처 기본값",
      afterCaptureLabel: "캡처 후 동작",
      copyAfterCapture: "클립보드에 복사",
      saveAfterCapture: "파일로 저장",
      saveAfterCaptureHint: (dir) => `파일 저장 경로(${dir})와 포맷으로 자동 저장해요.`,
      openEditorAfterCapture: "편집창 띄우기",
      includeShadow: "특정 창 캡처 시 창 그림자 포함",
      defaultDelay: "기본 지연 시간",
      sectionShortcuts: "글로벌 단축키",
      shortcutPlaceholder: "키 조합 입력",
    },
    shortcuts: {
      region: "영역 캡처",
      window: "특정 창 캡처",
      fullscreen: "현재 모니터 전체",
      delayed: "지연 캡처",
      lastRegion: "직전 영역 재캡처",
      recordRegion: "영역 녹화 / 일시정지",
      recordFullscreen: "전체 화면 녹화 / 일시정지",
      recordWindow: "특정 창 녹화 / 일시정지",
      recordStop: "녹화 정지",
    },
    about: {
      title: "Godseon Snap",
      close: "닫기",
      subtitle:
        "macOS · Windows · Linux용 화면 캡처 · 주석 편집 · 오프라인 OCR · 다중 QR 스캔 · 화면 녹화 도구",
      developer: "개발자",
      developerName: "GodSeon",
      copyright: "카피라이트",
      copyrightText: "Copyright © 2026 afy0817. All rights reserved.",
      license: "라이선스",
      licenseName: "MIT License",
      privacy: "개인정보 보호",
      privacyText:
        "모든 화면 캡처 · 주석 편집 · OCR · QR 스캔 · 화면 녹화는 기기 내부에서 로컬로 처리되며 외부 서버로 이미지나 영상을 전송하지 않습니다.",
      ocrStack: "ONNX Runtime (오프라인 OCR)",
      ffmpegStack: "FFmpeg (외부 설치 연동)",
      repo: "GitHub 저장소",
      releases: "릴리즈 노트",
      issues: "버그 제보 · 제안",
      privacyLink: "개인정보 처리방침",
    },
  },
  en: {
    header: {
      region: "Region",
      window: "Window",
      currentMonitor: "Monitor",
      allMonitors: "All Monitors",
      lastRegion: "Last Region",
      clipboard: "Clipboard",
      settings: "Settings",
      about: "About",
      home: "Home",
      homeTitle: "Back to Home",
      homeAria: "Home",
      captureSection: "Capture",
      captureSectionSub: "Still",
    },
    subbar: {
      delay: "Delay",
      seconds: (n) => `${n}s`,
      targetRegion: "Region",
      targetWindow: "Window",
      targetCurrentMonitor: "Current Monitor",
      targetAllMonitors: "All Monitors",
      startTimer: "Start",
      record: "Record",
      recordRegion: "Record Region",
      recordFullscreen: "Record Screen",
      recordWindow: "Record Window",
    },
    banners: {
      macosPermission:
        "macOS Screen Recording permission is required. If already enabled after an update, remove Godseon Snap with '-' and add it again, then restart the app.",
      requestPermission: "Open Settings",
      restartApp: "Restart App",
      waylandNotice:
        "Wayland restricts app-level global shortcuts and arbitrary window coordinates; capture uses xdg-desktop-portal fallback.",
      emptyHint: "Pick a capture or recording mode, or press a global shortcut to begin.",
      unassigned: "Not set",
      settingsSaved: "Settings saved.",
      captureDone: (w, h, copied, savedPath) => {
        const parts = [`Captured (${w} × ${h})`];
        if (copied) parts.push("Copied to clipboard");
        if (savedPath) parts.push(`Saved: ${savedPath}`);
        return parts.join(" · ");
      },
      clipboardLoaded: (w, h) => `Loaded from clipboard (${w} × ${h})`,
      recordingSaved: (path) => `Recording saved: ${path}`,
    },
    overlay: {
      region: "Region",
      window: "Window",
      recordRegion: "Record Region",
      recordWindow: "Record Window",
      shadow: "Shadow",
      cancel: "Cancel",
      cancelTitle: "Cancel (Esc)",
      hintRecordRegion: "Drag to select recording area → starts immediately · Esc Cancel",
      hintRecordWindow: "Click a window to start recording · Esc Cancel",
      hintWindow: "Click a window to capture · Space Switch mode · Esc Cancel",
      hintRegion: "Drag to capture · Shift Square · Scroll Zoom · C Copy color · Esc Cancel",
    },
    countdown: {
      waiting: "Delayed capture",
      cancelEsc: "Cancel (Esc)",
    },
    pin: {
      opacityToast: (pct) => `Opacity ${pct}%`,
      copiedToast: "Copied",
      savedToast: "Saved",
      closeTitle: "Close (Esc)",
      copyToClipboard: "Copy to Clipboard",
      saveToFile: "Save to File...",
      closePin: "Close Pin",
    },
    toast: {
      loading: "Loading recording result...",
      savedTitle: "Recording Saved",
      close: "Close",
      openFolder: "Open Folder",
      copyPath: "Copy Path",
      copied: "Copied",
    },
    transform: {
      resizeTitle: "Resize Image",
      widthPx: "Width (px)",
      heightPx: "Height (px)",
      lockRatio: "Lock aspect ratio",
      expandTitle: "Expand Canvas (Add Padding)",
      topPx: "Top (px)",
      rightPx: "Right (px)",
      bottomPx: "Bottom (px)",
      leftPx: "Left (px)",
      background: "Background",
      solid: "Solid",
      transparent: "Transparent",
      cancel: "Cancel",
      apply: "Apply",
    },
    editor: {
      copiedClipboard: "Copied to clipboard.",
      savedPath: (path) => `Saved: ${path}`,
      pinned: "Pinned to screen.",
      ocrRunning: "Running local ONNX OCR...",
      ocrDone: (lines) => `OCR complete (${lines} ${lines === 1 ? "line" : "lines"})`,
      ocrEmpty: "No text recognized.",
      qrFound: (count) => `Detected ${count} QR ${count === 1 ? "code" : "codes"}`,
      qrNotFound: "No QR code found in image.",
      colorCopied: (value) => `Copied color: ${value}`,
      textPlaceholder: "Enter text (Ctrl/Cmd+Enter to commit)",
      inspectAria: "OCR & QR Results",
      qrTitle: "QR Codes",
      qrMarkersTitle: "Show QR marker boxes on canvas",
      qrMarkers: "Pins",
      qrScan: "Scan",
      clear: "Clear",
      qrKindText: "Text",
      qrCopiedOne: (num) => `Copied QR #${num}.`,
      copy: "Copy",
      open: "Open",
      qrEmpty: "No QR codes detected.",
      qrCopiedAll: (count) =>
        count > 1 ? `Copied all ${count} QR codes.` : "Copied QR content to clipboard.",
      copyAll: "Copy All",
      copyAllCount: (count) => `Copy All (${count})`,
      ocrTitle: "OCR Text",
      ocrLinesCount: (lines) => `${lines}L`,
      ocrIdle: "Idle",
      ocrRegion: "Region",
      ocrFull: "Full",
      ocrPlaceholder: "Run Full or Region OCR to extract text here.",
      ocrCopied: "Copied OCR text to clipboard.",
      copyText: "Copy Text",
      annotationCount: (count) => `${count} ${count === 1 ? "annotation" : "annotations"}`,
    },
    toolbar: {
      groupTools: "Tools",
      groupShapes: "Shapes",
      groupImage: "Image",
      groupRecognize: "Recognize",
      groupExport: "Export",
      pen: "Pen",
      penDesc: "Draw freehand strokes",
      highlighter: "Highlighter",
      highlighterDesc: "Draw semi-transparent highlights",
      arrow: "Arrow",
      arrowDesc: "Draw pointer arrows",
      line: "Line",
      lineDesc: "Hold Shift to lock horizontal/vertical",
      rect: "Rect",
      rectDesc: "Hold Shift for square",
      ellipse: "Ellipse",
      ellipseDesc: "Hold Shift for circle",
      mosaic: "Mosaic",
      mosaicDesc: "Pixelate sensitive areas",
      blur: "Blur",
      blurDesc: "Softly blur sensitive areas",
      select: "Select",
      selectTitle: "Select & Move",
      selectDesc: "Select, move, or resize annotations",
      drawTitle: "Drawing Tools",
      drawDesc: "Choose Pen or Highlighter",
      text: "Text",
      textDesc: "Click to add text annotation",
      counter: "Step",
      counterTitle: "Step Counter",
      counterDesc: "Click to add 1, 2, 3 numbered badges",
      redactTitle: "Redaction Tools",
      redactDesc: "Choose Mosaic or Blur",
      eyedropper: "Picker",
      eyedropperTitle: "Color Picker",
      eyedropperDesc: "Click pixel to copy HEX/RGB",
      shapesTitle: "Shapes",
      shapesDesc: "Choose Arrow, Line, Rect, or Ellipse",
      undo: "Undo",
      undoTitle: "Undo",
      undoDesc: "Revert last change",
      redo: "Redo",
      redoTitle: "Redo",
      redoDesc: "Reapply undone change",
      crop: "Crop",
      cropTitle: "Crop Image",
      cropDesc: "Drag area, then press Enter or Apply",
      transform: "Transform",
      transformTitle: "Rotate & Size",
      transformDesc: "Rotate 90°, resize, or expand canvas",
      ocrTitle: "OCR Text Recognition",
      ocrDesc: "Extract text from region or full image",
      qrTitle: "QR Code Scan",
      qrDesc: "Detect all QR codes in image",
      drag: "Drag",
      dragTitle: "Drag & Drop",
      dragDesc: "Drag image directly into another app",
      pin: "Pin",
      pinTitle: "Pin to Screen",
      pinDesc: "Float as an always-on-top window",
      copy: "Copy",
      copyTitle: "Copy to Clipboard",
      copyDesc: "Copy edited image to clipboard",
      save: "Save",
      saveTitle: "Save",
      saveDesc: "Quick save or Save As",
      rotateCcw: "Rotate Left 90°",
      rotateCcwDesc: "Rotate counter-clockwise 90°",
      rotateCw: "Rotate Right 90°",
      rotateCwDesc: "Rotate clockwise 90°",
      resize: "Resize",
      resizeDesc: "Change width and height in pixels",
      expand: "Expand Canvas",
      expandDesc: "Add padding on top, right, bottom, left",
      ocrRegion: "Region OCR",
      ocrRegionDesc: "Extract text from dragged region",
      ocrFull: "Full Image OCR",
      ocrFullDesc: "Extract text from the entire image",
      quickSave: "Quick Save",
      quickSaveDesc: (shortcut) => `Save immediately to default folder (${shortcut})`,
      saveAs: "Save As...",
      saveAsDesc: "Choose destination and format (PNG/JPEG/WebP)",
      propColor: "Color",
      propStroke: "Width",
      propSize: "Size",
      propBlock: "Block",
      propBlur: "Radius",
      propOutline: "Outline",
      propBg: "Fill",
      propBgNone: "None",
      propBgSolid: "Solid",
      applyCrop: "Apply Crop",
      cancel: "Cancel",
      ocrRegionHint: "Drag a region to extract text into the right panel.",
      propFormat: "Format",
      copyHex: "Copy HEX",
      copyRgb: "Copy RGB",
      delete: "Delete",
      deleteTitle: "Delete Selected",
      deleteDesc: "Remove selected annotation",
    },
    settings: {
      title: "Settings",
      close: "Close",
      save: "Save Settings",
      saving: "Saving...",
      sectionGeneral: "General",
      languageLabel: "Language",
      langAuto: "System Auto",
      langKo: "한국어",
      langEn: "English",
      autostart: "Launch at login",
      autostartHint:
        "Start Godseon Snap in the background tray/menu bar when you sign in. Changes apply immediately.",
      trayResidentHint:
        "Closing the window keeps the app in the tray/menu bar. Use the tray menu to quit completely.",
      sectionUpdate: "App Updates",
      checkNow: "Check now",
      checking: "Checking...",
      checkOnStart: "Check for updates on start (single GitHub request)",
      currentVersion: (v) => `Current version v${v}`,
      latestVersion: (v) => `Up to date (v${v})`,
      updateAvailable: (v) => `New version v${v} is available`,
      updateFailed: (detail) => `Update check failed: ${detail}`,
      notChecked: "Not checked yet.",
      download: "Download",
      releaseNotes: "Release notes",
      skipVersion: "Skip this version",
      unskipVersion: "Unskip version",
      skippedTag: "Skipped",
      sectionRecording: "Screen Recording · FFmpeg",
      ffmpegFound: (ver, path) => `FFmpeg ${ver} found (${path})`,
      ffmpegMissing:
        "FFmpeg was not found. Install FFmpeg or specify its path to enable screen recording.",
      ffmpegDownloadPage: "FFmpeg Download Page",
      ffmpegPlaceholder: "Auto-detect (or enter path)",
      browse: "Browse",
      recordFormat: "Format",
      mp4Codec: "MP4 Codec",
      h265EncoderHint: (encoder) =>
        `H.265 encoder: ${encoder} · Smaller files, but Firefox or legacy players may not play it.`,
      h265Unavailable: "No usable H.265 encoder was found in the installed FFmpeg.",
      videoFps: "Video FPS",
      gifFps: "GIF FPS",
      audioMode: "Audio",
      audioNone: "Muted",
      audioSystem: "System Audio",
      audioMic: "Microphone",
      audioBoth: "System Audio + Mic",
      micDevice: "Microphone Device",
      defaultMic: "System Default Microphone",
      showCursor: "Show mouse cursor in recording",
      sectionSave: "Saving Files",
      defaultFolderHint: "Default folder (Pictures/GodseonSnap)",
      chooseFolder: "Choose Folder",
      filenameTemplate: "Filename template ({date} {time} {ms} {app} {seq})",
      stillFormat: "Default image format",
      jpegQuality: (q) => `JPEG quality (${q})`,
      sectionCapture: "Capture Defaults",
      afterCaptureLabel: "After capture",
      copyAfterCapture: "Copy to clipboard",
      saveAfterCapture: "Save to file",
      saveAfterCaptureHint: (dir) => `Auto-saves using Saving Files (${dir}) and format.`,
      openEditorAfterCapture: "Open editor window",
      includeShadow: "Include window shadow in window capture",
      defaultDelay: "Default delay",
      sectionShortcuts: "Global Shortcuts",
      shortcutPlaceholder: "Press shortcut",
    },
    shortcuts: {
      region: "Region Capture",
      window: "Window Capture",
      fullscreen: "Current Monitor",
      delayed: "Delayed Capture",
      lastRegion: "Recapture Last Region",
      recordRegion: "Record Region / Pause",
      recordFullscreen: "Record Fullscreen / Pause",
      recordWindow: "Record Window / Pause",
      recordStop: "Stop Recording",
    },
    about: {
      title: "Godseon Snap",
      close: "Close",
      subtitle:
        "Local screenshot, annotation, offline OCR, multi-QR scanner and screen recording tool for macOS, Windows and Linux",
      developer: "Developer",
      developerName: "GodSeon",
      copyright: "Copyright",
      copyrightText: "Copyright © 2026 afy0817. All rights reserved.",
      license: "License",
      licenseName: "MIT License",
      privacy: "Privacy",
      privacyText:
        "All screenshots, annotations, OCR, QR scans and recordings run locally on your device. No images or videos are sent to any server.",
      ocrStack: "ONNX Runtime (offline OCR)",
      ffmpegStack: "FFmpeg (external install)",
      repo: "GitHub Repository",
      releases: "Release Notes",
      issues: "Report Issue",
      privacyLink: "Privacy Policy",
    },
  },
};
