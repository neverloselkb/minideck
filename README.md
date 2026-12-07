# MiniDeck

Windows용 경량 소프트웨어 Stream Deck & 퀵 명령어 팔레트입니다.  
게임·방송·작업 중에 다른 창 포커스를 뺏지 않고(`WS_EX_NOACTIVATE`) 오디오, 미디어, 앱 실행, 창 제어, 매크로를 원클릭으로 조작할 수 있습니다.

## 주요 기능

### 오디오 · 미디어 제어 (확장프로그램 불필요)
- **브라우저별 음소거 토글**: Windows WASAPI 프로세스 단위로 Chrome, Edge, Whale, Brave, Opera, Firefox를 각각 독립 음소거/해제
- **미디어 재생 / 일시정지**: Windows SMTC(`GlobalSystemMediaTransportControls`)로 비활성 브라우저·앱의 미디어를 제어하며, 미지원 시 글로벌 미디어 키로 자동 폴백
- **마스터 볼륨 & 마이크 제어**: 실시간 볼륨 슬라이더, 볼륨 증감/프리셋, 시스템 음소거, 마이크 음소거
- **오디오 장치 원클릭 전환**: 기본 스피커(출력) / 마이크(입력) 장치를 버튼 하나로 전환

### 앱 · 자동화 · 창 제어
- **실행 & 제어**: 게임/프로그램 실행, URL 열기, 특정 앱 종료, CMD/PowerShell 명령 실행
- **입력 매크로**: 활성 창에 단축키 전송, 자주 쓰는 텍스트 스니펫 자동 붙여넣기
- **멀티 액션**: 여러 동작을 지정한 지연 시간(ms) 간격으로 연속 실행
- **창 & 시스템**: 특정 앱으로 창 전환, 현재 창 다음 모니터로 이동, 활성 창 항상 위 고정, 모니터별 스크린샷 촬영(클립보드 자동 복사), PC 잠금/모니터 끄기/절전
- **퀵 명령어 팔레트** (`Ctrl+Shift+Space`): 키보드만으로 타일·내장 명령·볼륨·실행 중인 창을 빠르게 검색 및 실행

### 프리미엄 UI & 커스터마이징
- **6종 테마 프리셋**: 옵시디언, 미드나잇, 그래파이트, 에메랄드, 로즈 느와르, 프로스트
- **4종 타일 질감**: 키캡(입체 물리 버튼), 글래스(반투명 유리), 네온(발광 테두리), 플랫
- **4종 버튼 눌림 효과 & 클릭 사운드**: 파동(Ripple), 글로우(Glow), 키캡 딥(Tactile), 미니멀 + Web Audio 합성 효과음(무음/소프트/기계식)
- **가로 / 세로 배치 방향**: 상단 가로 볼륨 바 + 행 우선 그리드 ↔ 좌측 세로 볼륨 페이더 + 열 우선 그리드 전환
- **타일 개별 꾸미기**: 이모지·커스텀 이미지(30%~150%, 1% 단위 크기 조절), 추천 컬러 팔레트, 드래그 앤 드롭 위치 이동, 실시간 미리보기
- **트레이 상주 & 닫기 동작 설정**: `✕` 버튼 클릭 시 트레이 숨기기 / 완전 종료 / 매번 묻기 선택 가능

## 기술 스택

- **Desktop / Backend**: [Tauri 2](https://v2.tauri.app/), Rust, Windows API (`windows` 0.58 — WASAPI, WinRT SMTC, Win32 Windowing)
- **Frontend**: TypeScript, Vite, Vanilla DOM & Plain CSS, Web Audio API

## 개발 및 빌드 방법

### 사전 요구 사항
- Windows 10/11
- [Node.js](https://nodejs.org/) (18+)
- [Rust](https://www.rust-lang.org/) + Visual Studio Build Tools (C++ 워크로드)

### 실행 및 빌드
```bash
# 의존성 설치
npm install

# 개발 모드 실행
npm run tauri dev

# 프론트엔드 타입 체크 및 빌드
npm run build

# Rust 단위 테스트
cargo test --manifest-path src-tauri/Cargo.toml

# 릴리즈 실행 파일 빌드 (src-tauri/target/release/minideck.exe)
npm run tauri -- build --no-bundle

# 설치 파일(NSIS)까지 함께 빌드
npm run tauri build
```

## 프로젝트 구조

```text
minideck/
├── src/
│   ├── deck/               # 메인 덱 뷰 및 타일/설정 모달
│   ├── palette/            # 퀵 명령어 팔레트 뷰
│   ├── ui/                 # 테마, SVG 아이콘, 눌림 효과, Web Audio 사운드
│   ├── styles.css          # 디자인 시스템 & 테마/효과 스타일
│   ├── api.ts              # Tauri IPC 래퍼
│   └── types.ts            # 설정 및 액션 타입 정의
└── src-tauri/
    └── src/
        ├── actions/        # 오디오(WASAPI), 미디어(SMTC), 입력, 실행, 스크린샷, 창 제어
        ├── config.rs       # 설정 로드/저장 및 기본 프리셋
        ├── hotkeys.rs      # 전역 단축키 및 창 표시/숨김 제어
        ├── win_focus.rs    # WS_EX_NOACTIVATE 포커스 비간섭 창 제어
        └── lib.rs          # Tauri 앱 초기화 및 커맨드 등록
```

## 설정 파일 위치

사용자 설정(`config.json`)은 아래 경로에 자동 저장됩니다.
- `%APPDATA%\MiniDeck\MiniDeck\config\config.json`
