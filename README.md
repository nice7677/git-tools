# git-diff-tools

IntelliJ IDEA의 Git 기능과 화면을 그대로 옮긴 데스크톱 Git 클라이언트입니다. macOS, Windows, Linux에서 동작합니다.

- **Commit 창**: 변경 파일 트리(체크한 파일만 커밋), Amend, Commit and Push, Rollback, Add to VCS
- **Diff 뷰어**: 좌우 비교 / 한 화면 비교, F7 / Shift+F7로 변경 위치 이동
- **Git Log**: 브랜치 그래프, 텍스트·해시·브랜치·작성자 필터, 커밋 상세, Checkout Revision, New Branch, Reset
- **Branches 팝업**: 검색, Checkout, New Branch, Merge into Current, Rename, Delete, ↑↓ 표시
- **Fetch / Update Project(Pull) / Push**: Push 대화상자에서 보낼 커밋 확인, force-with-lease 옵션
- **Console**: 실행한 git 명령과 출력
- 파일 변경을 자동으로 감지해서 화면을 갱신

## 기술 구성

Tauri 2를 씁니다. 백엔드는 Rust이고 시스템 `git` CLI를 호출합니다. 그래서 ssh 키, credential helper, hooks, gpg 서명 설정이 그대로 적용됩니다. 화면은 React와 TypeScript로 만들었고, diff는 Monaco Editor로 그립니다. Monaco는 앱에 포함되어 있어 오프라인에서도 동작합니다.

## 실행에 필요한 것

- `git` 2.30 이상
- 개발할 때: Rust(stable), Node.js 20 이상, [Tauri 사전 요구사항](https://tauri.app/start/prerequisites/)
  (Linux는 `libwebkit2gtk-4.1-dev` 등)

## 개발

```bash
npm install
npm run tauri dev                    # 개발 모드 실행
npm test                             # 프론트엔드 테스트 (Vitest)
cargo test --manifest-path src-tauri/Cargo.toml   # 백엔드 테스트
npm run tauri build                  # 현재 OS용 설치 파일 생성
```

빌드 결과물은 `src-tauri/target/release/bundle/` 아래에 생깁니다.
GitHub에 올리면 `.github/workflows/build.yml`이 macOS, Windows, Linux용 설치 파일을 모두 만듭니다.

명령줄에서 저장소 경로를 넘기면 그 저장소를 바로 엽니다.

```bash
git-diff-tools ~/projects/my-repo
```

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

## 다음 단계 계획

- 2단계: 3-way 충돌 해결 창, rebase, cherry-pick, revert, stash/shelve, 태그 관리, Annotate(blame)
- 3단계: 줄 단위 부분 커밋, 파일 히스토리, 브랜치 비교, interactive rebase
