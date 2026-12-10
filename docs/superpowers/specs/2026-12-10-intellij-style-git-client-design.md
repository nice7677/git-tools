# IntelliJ 스타일 Git 클라이언트 — 설계 (1단계)

작성일: 2026-12-10

## 의도 / 왜

사용자는 IntelliJ를 더 이상 쓰지 않지만, IntelliJ의 Git 기능과 UI에 익숙하다.
IntelliJ의 Git 관리 경험(Commit 창, Git Log, Branches 팝업, Diff 뷰어)을 그대로
옮긴 **독립 데스크톱 앱**을 만든다. macOS / Windows / Linux 모두에서 동작해야 한다.

## 목표 (1단계)

1. **저장소 열기**: 폴더 선택으로 열기, 최근 프로젝트 목록(앱 재시작 후에도 유지).
   열린 저장소가 git 저장소가 아니면 안내.
2. **Commit 툴 윈도우** (IntelliJ 좌측 Commit 탭과 동일한 형태)
   - 변경 파일 트리: Changes(수정/추가/삭제/이름변경) + Unversioned Files 그룹,
     디렉터리별 그룹핑, 파일/그룹 체크박스
   - 파일 상태 색상: 수정=파랑, 추가=초록, 삭제=회색, Unversioned=빨강/갈색 (IntelliJ 규칙)
   - 커밋 메시지 입력창, `Amend` 체크박스(체크 시 직전 커밋 메시지 로드)
   - `Commit`, `Commit and Push...` 버튼
   - 파일 우클릭: Show Diff, Rollback(변경 되돌리기, 확인 대화상자), 새 파일 Add to VCS / 삭제
   - 파일 더블클릭 → Diff 뷰어
3. **Diff 뷰어**
   - 좌우(side-by-side) 비교, 변경 블록 색 강조(IntelliJ Darcula 색상), 줄 번호
   - 다음/이전 변경으로 이동(F7 / Shift+F7), 변경 개수 표시
   - 대상: 작업트리 vs HEAD, 커밋 vs 부모 커밋
   - 바이너리/대용량 파일은 "Binary file" 등 안내 표시
4. **Git 툴 윈도우 — Log 탭** (하단 패널)
   - 커밋 목록: 그래프(브랜치 레인 색상), 제목, 브랜치/태그 라벨, 작성자, 날짜
   - 필터: 텍스트 검색, Branch, User
   - 커밋 선택 → 오른쪽에 변경 파일 트리 + 커밋 상세(해시, 작성자, 날짜, 전체 메시지)
   - 변경 파일 더블클릭 → Diff 뷰어
   - 커밋 우클릭: Copy Revision Number, Checkout Revision, New Branch..., Create Tag...(2단계면 숨김), Reset Current Branch to Here...(soft/mixed/hard)
   - 대량 히스토리: 페이지 단위로 로드(무한 스크롤), 수만 커밋에서도 멈추지 않을 것
5. **Branches 팝업** (IntelliJ 하단 상태바/상단 툴바의 브랜치 위젯)
   - 현재 브랜치 표시, 클릭 시 팝업: 검색, `+ New Branch...`, Local / Remote 그룹
   - 브랜치별 서브메뉴: Checkout, New Branch from..., Merge into Current, Rename..., Delete
   - incoming/outgoing 커밋 수 표시(↑2 ↓1)
6. **원격 작업**: Fetch, Pull(merge 방식 기본), Push(Push 대화상자: 보낼 커밋 목록 확인 후 Push, 업스트림 없으면 설정, Force Push 옵션)
7. **상단 툴바 / 상태 표시**: VCS 위젯(브랜치명), Update Project(Pull), Commit, Push 아이콘, 진행 중 작업 표시줄,
   작업 결과/에러 알림(IntelliJ 풍 balloon 알림), git 명령 출력 Console 탭(Git 툴 윈도우 안)
8. **변경 자동 감지**: 파일 시스템 감시로 작업트리 변경 시 Commit 창 자동 갱신(디바운스).

## 비목표 (1단계에서 안 하는 것)

- 2단계: 충돌 해결 3-way merge 창, rebase, cherry-pick, revert, stash/shelve, 태그 관리, Annotate(blame)
- 3단계: 줄 단위 부분 커밋(chunk staging), 파일 히스토리, 브랜치 비교, interactive rebase
- 코드 편집기 기능(파일 편집, 프로젝트 트리 탐색) — Git 도구이지 IDE가 아님
- GitHub/GitLab PR 연동
- 다중 저장소 동시 관리(한 창 = 한 저장소, 창은 여러 개 열 수 있음)

1단계에서 충돌이 나면(merge/pull): 충돌 파일을 Commit 창에 "Merge Conflicts" 그룹으로 보여주고,
알림으로 안내한다. 해결은 외부 편집 후 Add로 마무리(3-way 창은 2단계).

## 반-목표 (이러면 실패)

- IntelliJ와 다르게 생긴/동작하는 UI. 사용자는 IntelliJ 손에 익은 그대로를 원한다.
  레이아웃, 아이콘 배치, 색, 단축키(Cmd/Ctrl+K 커밋, Cmd/Ctrl+Shift+K 푸시, Cmd/Ctrl+T 업데이트, F7 등)를 따른다.
- git 명령이 사용자의 기존 설정(ssh 키, credential helper, hooks, gpg 서명)을 무시하는 것.
- 큰 저장소에서 UI가 멈추는 것.
- 데이터 손실: 파괴적 동작(Rollback, hard reset, 브랜치 삭제, force push)은 반드시 확인 대화상자.

## 제약

- macOS / Windows / Linux 모두 빌드·실행 가능
- 사용자 요청: **Rust로 작성**
- 시스템에 설치된 `git`(2.30+)을 사용

## 접근 방식 (검토한 것)

| 방식 | 장점 | 단점 | 결정 |
|------|------|------|------|
| **Tauri 2 (Rust 백엔드 + React/TS 화면)** | Rust 요구 충족, IntelliJ 외형 재현 쉬움, Monaco diff 사용 가능, 앱 작고 가벼움, 3개 OS 빌드 | 화면은 웹 기술 | **선택** |
| 순수 Rust GUI (egui / iced / Slint) | 100% Rust | IntelliJ 외형·diff 뷰어·트리·가상 스크롤 전부 직접 구현해야 함, 개발 속도 크게 느림 | 제외 |
| Electron + Node | 생태계 큼 | Rust 아님, 무거움 | 제외(사용자 Rust 요청) |

## 결정된 설계 (어떻게)

### 구조
- **Tauri 2** 앱. 백엔드 `src-tauri/` (Rust), 프론트엔드 `src/` (React 18 + TypeScript + Vite).
- **Git 실행**: Rust에서 시스템 `git` CLI를 `std::process::Command`(또는 tokio::process)로 호출하고
  porcelain/정형 출력(`status --porcelain=v2 -z`, `log --format=...%x00`, `for-each-ref --format`)을 파싱.
  이유: IntelliJ도 CLI를 사용하며, 사용자 ssh/credential/hooks/gpg 설정을 그대로 존중.
  `GIT_TERMINAL_PROMPT=0`로 프롬프트 대기 방지, 인증 실패는 에러로 노출(인증 UI는 credential helper에 위임).
  Windows에서 콘솔 창이 뜨지 않도록 `CREATE_NO_WINDOW` 플래그.
- **Tauri command**들로 프론트와 통신(`git_status`, `git_log`, `git_diff_file`, `git_commit`, `git_branches`, `git_checkout`, `git_fetch/pull/push` ...).
  오래 걸리는 작업(fetch/pull/push)은 비동기 + 진행 이벤트를 프론트로 emit, Console 탭에 출력 스트리밍.
- **Log 그래프 레인 계산은 Rust에서** 수행(부모 해시 기반 레인 할당), 프론트는 그리기만.
- **파일 감시**: `notify` crate, `.git` 내부 변화(HEAD, refs, index)와 작업트리 변화 모두 감지, 300ms 디바운스 후 이벤트.
- **Diff 뷰어**: Monaco Editor의 DiffEditor(읽기 전용), 좌=기준 버전 내용, 우=비교 버전 내용을 Rust에서 `git show <rev>:<path>`로 가져옴.
- **설정/최근 프로젝트**: OS별 앱 설정 디렉터리에 JSON 저장.

### UI (IntelliJ New UI 다크 테마 기준)
```
┌───────────────────────────────────────────────────────────────┐
│ [≡] project-name ▾   ⎇ main ▾      ↓Update  ✓Commit  ↑Push    │  ← 메인 툴바
├──┬──────────────────────────┬─────────────────────────────────┤
│C │ Commit                   │                                 │
│o │ ▾ Changes  3 files       │      (Diff 뷰어 탭 영역 /        │
│m │   ☑ M src/main.rs        │       열린 diff 없으면 빈 화면)  │
│m │   ☑ A README.md          │                                 │
│i │ ▸ Unversioned Files 1    │                                 │
│t │ ┌──────────────────────┐ │                                 │
│  │ │ Commit message       │ │                                 │
│  │ └──────────────────────┘ │                                 │
│  │ ☐ Amend  [Commit][C&P..] │                                 │
├──┴──────────────────────────┴─────────────────────────────────┤
│ Git:  Log | Console                                           │
│ [search][Branch▾][User▾] │ ● main  Fix bug    lee  오늘 14:02 │ 변경 파일 트리   │
│                          │ │● feat Add x      lee  어제       │ + 커밋 상세      │
├───────────────────────────────────────────────────────────────┤
│ 상태바:  작업 진행 표시                          ⎇ main ↑1 ↓0 │
└───────────────────────────────────────────────────────────────┘
```
- 좌측 세로 아이콘 스트라이프(툴 윈도우 버튼), 패널 크기 조절 스플리터, 패널 접기.
- 색상 토큰은 IntelliJ New UI Dark(배경 #1E1F22 / 패널 #2B2D30, 선택 #2E436E, 수정 파랑 #6897BB 계열 등)를 CSS 변수로 정의.
  라이트 테마는 토큰만 바꿔 지원(1단계는 다크 기본, 라이트 전환 옵션).
- 폰트: UI는 시스템 폰트(Inter 계열), 코드/diff는 JetBrains Mono(번들, OFL 라이선스).
- 아이콘: 오픈 라이선스 아이콘(예: JetBrains IntelliJ Platform Icons는 Apache 2.0) 사용.
- 단축키: macOS는 Cmd, Windows/Linux는 Ctrl. Commit Cmd/Ctrl+K, Push Cmd/Ctrl+Shift+K, Update Cmd/Ctrl+T,
  Git 툴윈도우 Cmd/Alt+9, Commit 툴윈도우 Cmd/Alt+0, Branches Ctrl+Shift+` 류(IntelliJ 기본값 따름).

### 배포
- `tauri build`로 macOS(.dmg), Windows(.msi/.exe), Linux(.AppImage/.deb) 생성.
- GitHub Actions 매트릭스로 3개 OS 빌드 워크플로 포함(코드 서명은 범위 밖).

### 테스트
- Rust: git 파서/레인 계산 유닛 테스트, 임시 저장소를 만들어 실제 git 명령을 돌리는 통합 테스트.
- 프론트: 핵심 컴포넌트(변경 트리, 브랜치 팝업 필터) 유닛 테스트(Vitest).

## 빌더에게 남기는 것 (Claude 판단으로 정함 — 사용자 확인 대상)

- 커밋 모델: IntelliJ 기본처럼 스테이징 영역을 노출하지 않음. 체크된 파일만 커밋
  (체크된 Unversioned 파일은 `git add` 후, 나머지는 `git commit --only -- <paths>` 형태로 처리,
  다른 파일의 기존 스테이징 상태는 건드리지 않음).
- git 실행 파일 탐색: PATH의 `git` → OS 기본 위치(Windows `C:\Program Files\Git\cmd\git.exe`) 순, 설정에서 경로 지정 가능.
- 앱 이름: `git-tools` (2026-12-10 git-diff-tools에서 변경).
- Pull 기본 방식은 merge(IntelliJ 기본값), rebase 옵션은 2단계.
- 최근 프로젝트 최대 20개.
- 상태 관리 라이브러리, 컴포넌트 구조, 가상 스크롤 구현 방식은 빌더 재량.
- 개발 환경: Rust(rustup) 설치 필요 — 현재 머신에 없음.
