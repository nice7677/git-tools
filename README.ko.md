# git-tools

[English](README.md) · **한국어**

IntelliJ IDEA의 Git 기능과 화면을 독립 앱으로 옮긴 데스크톱 Git 클라이언트입니다. IntelliJ의 Git 작업 방식은 좋지만 IDE는 더 이상 쓰지 않는 사람을 위해 만들었습니다. macOS, Windows, Linux에서 동작하고 라이트/다크 테마를 지원합니다.

> git-tools는 독립 프로젝트이며 JetBrains와 제휴하거나 후원·보증을 받은 관계가 아닙니다. IntelliJ IDEA는 JetBrains s.r.o.의 상표입니다.

## 기능

**일상 작업**
- **Commit 창**: 파일별 체크박스가 있는 변경 트리(체크한 파일만 커밋), Amend, Commit and Push, Rollback, Add to VCS
- **줄 단위 부분 커밋**: 작업 중인 파일의 diff에서 변경 블록이나 줄을 골라 그 부분만 커밋 (나머지는 그대로 남음)
- **Diff 뷰어**: 좌우 비교 / 한 화면 비교, F7 / Shift+F7로 변경 위치 이동
- **Fetch / Update Project / Push**: Push 대화상자에서 보낼 커밋 확인, force-with-lease · 태그 push 옵션, Update는 merge 또는 rebase
- **Console**: 앱이 실행한 git 명령과 출력
- 파일 변경을 자동으로 감지해서 화면 갱신

**히스토리**
- **Git Log**: 브랜치 그래프, 텍스트·해시·브랜치·작성자 필터, 커밋 상세, Checkout Revision, New Branch, Reset(soft / mixed / hard / keep)
- **파일 히스토리**: 파일 우클릭 "Show History" — 이름 변경을 따라가며 각 시점의 diff
- **Annotate**: 줄마다 git blame, 줄을 클릭하면 Log에서 해당 커밋 선택
- **브랜치 비교**: "Compare with '<현재 브랜치>'" — 양쪽에만 있는 커밋과 파일 diff

**브랜치와 히스토리 편집**
- **Branches 팝업**: 검색, Checkout, New Branch, Merge, Rebase onto, Rename, Delete, ↑↓ 표시, 태그
- **Cherry-pick / Revert**: Log 우클릭
- **Interactive rebase**: "Interactively Rebase from Here…" — pick / reword / edit / squash / fixup / drop, 순서 변경 (편집기가 열리지 않음)
- **태그**: 생성(lightweight / annotated), Checkout, Merge, Push, Delete
- **Stash**: Stash 탭에서 Pop / Apply / Drop / Clear와 변경 파일 diff, untracked 포함 옵션

**충돌**
- **Conflicts 대화상자**: Accept Yours / Accept Theirs / Merge…, 양쪽이 각각 무엇을 했는지(수정 / 추가 / 삭제) 표시
- **3-way Merge 창**: Yours · Result · Theirs, 충돌 없는 변경은 자동으로 합치고 충돌마다 Accept Yours / Both / Theirs 또는 직접 편집
- **진행 중 작업 배너**: Merge / Rebase / Cherry-pick / Revert 중이면 Resolve · Continue · Skip · Abort

## 터미널에서 열기 (`git-tools` 명령)

Claude Code나 Codex 같은 AI 에이전트로 작업하다가 바뀐 내용을 바로 확인할 때 씁니다.

1. 앱에서 **Install Command-line Launcher…**를 누릅니다(Welcome 화면 또는 상단 프로젝트 메뉴).
   - macOS / Linux: `/usr/local/bin/git-tools`(쓰기 가능할 때) 또는 `~/.local/bin/git-tools`에 설치됩니다.
   - Windows: `%LOCALAPPDATA%\git-tools\bin\git-tools.cmd`에 설치되고 사용자 PATH에 자동으로 추가됩니다.
2. 터미널에서 실행합니다.

```bash
git-tools          # 현재 폴더가 속한 저장소 열기
git-tools .        # 같음
git-tools ~/work/api
```

- 앱을 띄운 뒤 바로 돌아오므로 터미널이나 에이전트 세션이 멈추지 않습니다.
- 앱은 하나만 실행되고 **저장소마다 창이 하나**씩 생깁니다. 이미 열린 저장소를 다시 부르면 그 창을 앞으로 가져옵니다.
- 하위 폴더에서 실행해도 저장소 최상위를 엽니다. 저장소가 아니면 에러를 출력하고 exit 1로 끝납니다.
- 앱 위치를 옮기면 런처를 다시 설치하세요.

## 테마

기본은 라이트입니다. 프로젝트 메뉴의 **Theme → Light / Dark / Sync with OS** 또는 Welcome 화면에서 바꿀 수 있고, 모든 창에 적용되며 기억됩니다.

## 단축키 (IntelliJ 기본값)

| 동작 | macOS | Windows / Linux |
|---|---|---|
| Commit | ⌘K | Ctrl+K |
| Push | ⇧⌘K | Ctrl+Shift+K |
| Update Project (Pull) | ⌘T | Ctrl+T |
| Commit 툴 윈도우 열기/닫기 | ⌘0 | Alt+0 |
| Git 툴 윈도우 열기/닫기 | ⌘9 | Alt+9 |
| Branches 팝업 | ⌃⇧` | Ctrl+Shift+` |
| Show Diff | ⌘D | Ctrl+D |
| Rollback | ⌘⌥Z | Ctrl+Alt+Z |
| 다음 / 이전 변경 | F7 / ⇧F7 | F7 / Shift+F7 |
| 커밋 메시지 입력 중 커밋 | ⌘Enter | Ctrl+Enter |

## 기술 구성

[Tauri 2](https://tauri.app)를 씁니다. Rust 백엔드가 설치된 `git` 명령을 직접 실행하므로 ssh 키, credential helper, hooks, gpg 서명 설정이 그대로 적용됩니다. 화면은 React와 TypeScript, diff는 Monaco Editor이며 앱에 포함되어 있어 오프라인에서도 동작합니다.

## 실행에 필요한 것

- `git` 2.30 이상
- 개발할 때: Rust(stable), Node.js 20 이상, [Tauri 사전 요구사항](https://tauri.app/start/prerequisites/) (Linux는 `libwebkit2gtk-4.1-dev` 등)

## 개발

```bash
npm install
npm run tauri dev                                  # 개발 모드 실행
npm test                                           # 프론트엔드 테스트 (Vitest)
cargo test --manifest-path src-tauri/Cargo.toml    # 백엔드 테스트
npm run tauri build                                # 현재 OS용 설치 파일 생성
```

빌드 결과물은 `src-tauri/target/release/bundle/` 아래에 생깁니다. GitHub에서는 `.github/workflows/build.yml`이 macOS, Windows, Linux용 설치 파일을 만듭니다.

## 라이선스

[MIT](LICENSE). 앱에 포함된 오픈소스 구성요소는 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)에 있습니다.
