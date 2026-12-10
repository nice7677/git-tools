# IntelliJ 스타일 Git 클라이언트 (1단계) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** IntelliJ의 Commit 창 / Git Log / Branches 팝업 / Diff 뷰어 / Fetch·Pull·Push를 재현한 크로스플랫폼 데스크톱 Git 클라이언트.

**Architecture:** Tauri 2 앱. Rust 백엔드가 시스템 `git` CLI를 실행·파싱하고 Tauri command/event로 노출. React+TS 프론트가 IntelliJ New UI Dark 외형으로 렌더링하며, diff는 Monaco DiffEditor.

**Tech Stack:** Rust (tauri 2, serde, notify, tempfile[dev]), React 18, TypeScript, Vite, zustand, @monaco-editor/react, @tanstack/react-virtual, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-10-intellij-style-git-client-design.md`

## Global Constraints

- macOS / Windows / Linux 빌드 가능. Windows에서 git 실행 시 `CREATE_NO_WINDOW` (0x08000000).
- 모든 git 호출: env `GIT_TERMINAL_PROMPT=0`, `LC_ALL=C`(파싱 안정), `-c core.quotepath=false`, 경로 출력은 가능한 `-z`.
- git 탐색: PATH의 `git` → Windows `C:\Program Files\Git\cmd\git.exe` → 설정값.
- 파괴적 동작(Rollback, hard reset, 브랜치 삭제, force push)은 반드시 확인 대화상자.
- 단축키(mac Cmd / 그 외 Ctrl): Commit `K`, Push `Shift+K`, Update `T`, Commit 툴윈도우 `0`(mac Cmd, 그 외 Alt), Git 툴윈도우 `9`(동일), 다음/이전 변경 `F7`/`Shift+F7`.
- 색 토큰(다크): bg `#1E1F22`, panel `#2B2D30`, border `#393B40`, text `#DFE1E5`, textMuted `#868A91`, selection `#2E436E`, accent `#3574F0`, modified `#6C9FE0`(파랑), added `#5FB865`(초록), deleted `#868A91`(회색), unversioned `#D5756C`(빨강), conflict `#D5756C` 굵게.
- 최근 프로젝트 최대 20개, OS 앱 설정 디렉터리 `recent.json`.
- 커밋: 스테이징 미노출. 체크된 파일만 커밋, 체크 안 된 파일의 index 상태는 보존.
- Pull 기본 merge(`git pull --no-rebase`).

## Review Focus

1. 한글/공백/특수문자 파일명 — 깨지지 않고 표시·커밋·diff 되어야 함 (status/commit 테스트에 `한글 파일.txt` 포함).
2. 커밋이 하나도 없는 새 저장소 — status/log/amend/diff가 에러 없이 빈 상태 표시 (status·log·content 테스트에 포함).
3. detached HEAD — 브랜치 위젯에 짧은 해시 표시, Log 동작 (branches 테스트에 포함).
4. 인증이 필요한 push/fetch — 멈추지 않고 에러로 끝나야 함 (`GIT_TERMINAL_PROMPT=0`, runner 테스트에서 env 확인).
5. 거대 히스토리 — Log 로드가 UI를 막지 않음: 백엔드 async + 가상 스크롤 (log 테스트에서 1,000 커밋 저장소 로드 < 2s).

---

## File Structure

```
src-tauri/
  Cargo.toml, tauri.conf.json, build.rs, capabilities/default.json
  src/main.rs            진입점 → lib::run()
  src/lib.rs             Tauri builder, state, command 등록
  src/state.rs           AppState { repos: Mutex<HashMap<String, RepoCache>>, watchers }
  src/commands.rs        #[tauri::command] 얇은 래퍼 (git::* 호출, 에러→String)
  src/error.rs           GitError enum + Serialize
  src/git/mod.rs
  src/git/runner.rs      git 바이너리 탐색, run(), run_streaming()
  src/git/status.rs      porcelain v2 -z 파서, status()
  src/git/commit.rs      commit, last_message, rollback, add_to_vcs, delete_unversioned
  src/git/log.rs         log 로드/파싱, 필터, reset, checkout_revision
  src/git/graph.rs       레인 계산
  src/git/content.rs     파일 내용 (rev:path / 작업트리)
  src/git/branches.rs    브랜치 목록·ahead/behind·checkout·create·delete·rename·merge·head 정보
  src/git/remote.rs      fetch/pull/push, outgoing 커밋
  src/recent.rs          최근 프로젝트 저장
  src/watcher.rs         notify 감시 + 디바운스 이벤트
  tests/common/mod.rs    임시 저장소 헬퍼
  tests/*.rs             통합 테스트
src/
  main.tsx, App.tsx, store.ts, shortcuts.ts
  api/types.ts, api/git.ts
  theme/tokens.css, theme/base.css
  components/{Toolbar,ToolStripe,StatusBar,Splitter,ContextMenu,Dialog,Icon}.tsx
  features/welcome/WelcomeScreen.tsx
  features/commit/{CommitPanel.tsx, ChangesTree.tsx, buildTree.ts, buildTree.test.ts}
  features/diff/{DiffTabs.tsx, DiffView.tsx}
  features/log/{LogPanel.tsx, GraphCell.tsx, CommitDetails.tsx}
  features/branches/{BranchesPopup.tsx, filterBranches.ts, filterBranches.test.ts}
  features/push/PushDialog.tsx
  features/notify/Notifications.tsx
  features/console/ConsolePanel.tsx
.github/workflows/build.yml
```

## 공용 타입 (Rust → serde camelCase → TS `api/types.ts`에 동일 정의)

```rust
enum ChangeKind { Modified, Added, Deleted, Renamed, Unversioned, Conflicted }
struct FileChange { path: String, orig_path: Option<String>, kind: ChangeKind }
struct RefLabel { name: String, kind: RefKind }          // RefKind { Head, LocalBranch, RemoteBranch, Tag }
struct CommitInfo { hash, short_hash, parents: Vec<String>, author_name, author_email,
                    author_time: i64 /*unix s*/, subject, body: String, refs: Vec<RefLabel> }
struct GraphEdge { from_lane: u16, to_lane: u16, color: u16 }   // 이 행 → 다음 행 선분
struct GraphRow { lane: u16, color: u16, edges_up: Vec<GraphEdge>, edges_down: Vec<GraphEdge> }
struct LogFilter { text: Option<String>, branch: Option<String>, author: Option<String> }
struct LogPage { total: usize, start: usize, commits: Vec<CommitInfo>, graph: Option<Vec<GraphRow>> }
enum FileContent { Text { text: String }, Binary, TooLarge { size: u64 }, Missing }   // tag="type"
struct BranchInfo { name: String, is_remote: bool, is_current: bool, upstream: Option<String>,
                    ahead: u32, behind: u32, last_commit_time: i64 }
struct HeadInfo { branch: Option<String>, detached_hash: Option<String>, ahead: u32, behind: u32,
                  upstream: Option<String>, has_commits: bool }
struct RecentProject { path: String, name: String, opened_at: i64 }
// events: "repo-changed" {repo}, "git-console" {repo, line, isError}, "git-op" {repo, op, running}
```

---

### Task 1: 프로젝트 골격 + IntelliJ 셸 레이아웃

**Files:** Create: Tauri 2 + React-TS 스캐폴드 전체, `src/theme/*.css`, `src/components/{Toolbar,ToolStripe,StatusBar,Splitter}.tsx`, `src/App.tsx`, `.gitignore`

- [ ] Step 1: `git init`, `npm create tauri-app`(react-ts, npm) 결과를 현재 폴더에 배치, identifier `com.gitdifftools.app`, productName `git-diff-tools`, 창 1280×800 min 900×600.
- [ ] Step 2: 의존성 추가 — npm: zustand, @monaco-editor/react, monaco-editor, @tanstack/react-virtual, @tauri-apps/plugin-dialog, vitest; cargo: serde(derive), serde_json, notify, tauri-plugin-dialog, dirs, (dev) tempfile.
- [ ] Step 3: 셸: 상단 Toolbar(프로젝트명 ▾, 브랜치 위젯, Update/Commit/Push 버튼), 좌측 ToolStripe(Commit 아이콘), 좌측 패널 | 메인(diff 탭 영역) | 하단 Git 패널(Log/Console 탭), StatusBar. Splitter로 좌측 폭·하단 높이 조절, 툴윈도우 접기.
- [ ] Step 4: 검증 — `npm run build` 성공, `cargo check` 성공, `npm run tauri dev`로 창이 뜨고 다크 셸이 보임.
- [ ] Step 5: Commit `chore: scaffold tauri app with intellij-style shell`

### Task 2: git runner

**Files:** Create `src-tauri/src/git/{mod,runner}.rs`, `src-tauri/src/error.rs`, `src-tauri/tests/common/mod.rs`, `src-tauri/tests/runner.rs`

**Interfaces — Produces:**
- `pub fn git_binary() -> PathBuf`
- `pub fn run(repo: &Path, args: &[&str]) -> Result<String, GitError>` (stdout, 비정상 종료 시 `GitError::Command{ code, stderr }`)
- `pub fn run_bytes(repo: &Path, args: &[&str]) -> Result<Vec<u8>, GitError>`
- `pub fn run_streaming(repo: &Path, args: &[&str], on_line: impl FnMut(&str, bool)) -> Result<(), GitError>` (stdout/stderr 줄 단위 콜백, bool=stderr)
- `pub fn command(repo:&Path) -> Command` (공통 env/플래그가 적용된 Command)
- tests/common: `TestRepo::new() -> TestRepo { dir: TempDir }`, `.path()`, `.write(rel, content)`, `.git(args) -> String`, `.commit_all(msg)`; init 시 user.name/email 설정, `init.defaultBranch=main`.

- [ ] Step 1: 테스트 `run_returns_stdout` (`git rev-parse --is-inside-work-tree` == "true"), `run_error_has_stderr` (`git rev-parse HEAD` on 빈 저장소 → Err Command, stderr 비어있지 않음), `command_sets_no_prompt_env` (`command().get_envs()`에 GIT_TERMINAL_PROMPT=0).
- [ ] Step 2: 실패 확인 `cargo test --test runner`.
- [ ] Step 3: 구현.
- [ ] Step 4: 통과 확인.
- [ ] Step 5: Commit.

### Task 3: status

**Files:** Create `src-tauri/src/git/status.rs`, `src-tauri/tests/status.rs`

**Interfaces — Produces:** `pub fn status(repo:&Path) -> Result<Vec<FileChange>, GitError>`, `pub fn parse_porcelain_v2(raw:&[u8]) -> Vec<FileChange>`

`git status --porcelain=v2 -z --untracked-files=all`. kind 결정: `u` 엔트리→Conflicted, `?`→Unversioned, `2`→Renamed(orig_path), `1`의 XY 중 '.'이 아닌 문자: A→Added, D→Deleted, 그 외 Modified (index/worktree 어느 쪽이든).

- [ ] Step 1: 테스트 — `status_empty_repo_lists_unversioned` (커밋 없는 저장소 + `한글 파일.txt` → [Unversioned "한글 파일.txt"]), `status_modified_added_deleted_renamed` (a 수정, b 추가 후 add, c 삭제, d→e `git mv` → 각 kind 및 e.orig_path=="d"), `status_conflict` (두 브랜치 같은 줄 수정 후 merge → Conflicted).
- [ ] Step 2–5: 실패 확인 → 구현 → 통과 → Commit.

### Task 4: commit / rollback / add

**Files:** Create `src-tauri/src/git/commit.rs`, `src-tauri/tests/commit.rs`

**Interfaces — Produces:**
- `pub fn commit(repo:&Path, message:&str, paths:&[String], amend:bool) -> Result<String /*new hash*/, GitError>`
- `pub fn last_commit_message(repo:&Path) -> Result<Option<String>, GitError>` (커밋 없으면 None)
- `pub fn rollback(repo:&Path, changes:&[FileChange]) -> Result<(), GitError>`
- `pub fn add_to_vcs(repo:&Path, paths:&[String])`, `pub fn delete_unversioned(repo:&Path, paths:&[String])`

commit 알고리즘: 경로 중 Unversioned/Added/Renamed 대상은 `git add -- <paths>`(rename은 orig_path 포함), 이후 `git commit -m <msg> [--amend] --only -- <paths(+orig_paths)>`. 첫 커밋(HEAD 없음)이면 `--only` 대신 index 리셋 없이 add 후 `git commit -- <paths>`. amend+paths 비었으면 `git commit --amend --only -m`. rollback: Added→`git rm --cached -f` 후 파일 삭제는 하지 않음(IntelliJ: Added rollback은 unversioned로 되돌림), Modified/Deleted→`git restore --source=HEAD --staged --worktree -- p`, Renamed→새 경로 rm --cached + 원 경로 restore.

- [ ] Step 1: 테스트 — `commit_only_selected_files` (a,b 수정, b는 미리 `git add`; a만 커밋 → HEAD 변경 파일 a만, b는 여전히 staged 상태 유지), `commit_unversioned_with_korean_name`, `commit_first_commit_in_empty_repo`, `amend_replaces_message` (+ `last_commit_message`), `rollback_modified_restores_content`, `rollback_added_makes_unversioned`.
- [ ] Step 2–5.

### Task 5: log + graph

**Files:** Create `src-tauri/src/git/{log,graph}.rs`, `src-tauri/tests/log.rs`

**Interfaces — Produces:**
- `pub fn load_log(repo:&Path, filter:&LogFilter) -> Result<Vec<CommitInfo>, GitError>`
- `pub fn compute_graph(commits:&[CommitInfo]) -> Vec<GraphRow>`
- `pub fn changed_files(repo:&Path, hash:&str) -> Result<Vec<FileChange>, GitError>` (`git diff-tree --no-commit-id -r -M --name-status -z --root <hash>`; 머지 커밋은 첫 부모 기준 `-m --first-parent`)
- `pub fn reset(repo:&Path, hash:&str, mode:&str /*soft|mixed|hard*/)`, `pub fn checkout_revision(repo:&Path, hash:&str)`

load_log: `git log --topo-order --date-order? (topo만) --format=%H%x1f%h%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%D%x1f%s%x1f%b%x1e` + branch가 있으면 그 ref, 없으면 `--branches --remotes --tags HEAD`. text 필터→`-i --grep=<t>`(+ 해시 접두 일치는 프론트), author→`--author=<a>`. 커밋 없으면 빈 Vec. `%D` 파싱: `HEAD -> main`→Head+LocalBranch, `origin/x`→RemoteBranch(`refs/remotes` 목록과 대조 대신 `/` 포함 & 원격명 접두로 판정), `tag: v1`→Tag.

compute_graph (필터 text/author 있으면 호출하지 않고 graph=None):
```
lanes: Vec<Option<(hash, color)>>; next_color counter
for each commit c (row i):
  my = lanes 중 hash==c.hash 인 첫 index, 없으면 첫 빈칸(없으면 push) 에 새 color
  edges_up = 이전 행의 edges_down 그대로 (프론트가 위 절반을 그림)
  다른 lane 중 hash==c.hash → 해당 lane 비움 (my 로 합류; 이 합류는 edges_up 에서 to_lane=my 로 이미 표현)
  lanes[my] = parents[0] (색 유지) 또는 부모 없으면 None
  추가 부모 p: 이미 lanes 에 있으면 그 lane 으로 선, 없으면 첫 빈칸/push 에 새 color
  edges_down = 모든 살아있는 lane j 에 대해 (from = 현재행에서의 위치, to = j) — 현재 커밋에서 부모 lane 으로 가는 선 포함
  trailing None 제거
```
edges_up[k]는 위 행의 edges_down과 동일하게 저장해 행 단위 독립 렌더링이 가능하게 한다.

- [ ] Step 1: 테스트 — `log_empty_repo_is_empty`, `log_parses_refs_and_korean_subject`, `graph_linear_single_lane` (3커밋 모두 lane 0), `graph_branch_and_merge` (main←feature merge: 머지 커밋 행 edges_down에 to_lane 0과 1 존재, feature 커밋은 lane 1), `changed_files_for_root_commit`, `log_1000_commits_under_2s`.
- [ ] Step 2–5.

### Task 6: 파일 내용

**Files:** Create `src-tauri/src/git/content.rs`, `src-tauri/tests/content.rs`

**Interfaces — Produces:** `pub fn file_content(repo:&Path, rev:Option<&str> /*None=작업트리*/, path:&str) -> Result<FileContent, GitError>`

`git cat-file -s rev:path` 크기 > 5 MiB → TooLarge; `git show rev:path` 바이트(존재 안 하면 Missing). 작업트리는 직접 읽기. 앞 8000바이트에 NUL 있으면 Binary, UTF-8 아니면 lossy.

- [ ] Step 1: 테스트 — `content_head_vs_worktree`, `content_missing_in_head_for_new_file`, `content_binary_detected`, `content_head_in_empty_repo_is_missing`.
- [ ] Step 2–5.

### Task 7: 브랜치

**Files:** Create `src-tauri/src/git/branches.rs`, `src-tauri/tests/branches.rs`

**Interfaces — Produces:** `list_branches(repo) -> Vec<BranchInfo>`, `head_info(repo) -> HeadInfo`, `checkout(repo, name, is_remote)` (remote면 `git checkout --track origin/x`, 로컬 이미 있으면 그걸 checkout), `create_branch(repo, name, start_point:Option<&str>, checkout:bool)`, `delete_branch(repo, name, force:bool)`, `rename_branch(repo, old, new)`, `merge_into_current(repo, name) -> Result<String, GitError>` (충돌 시 Err 아님: 출력 반환, status가 Conflicted로 보여줌).

`git for-each-ref --format=%(refname)%1f%(upstream:short)%1f%(upstream:track,nobracket)%1f%(committerdate:unix)%1f%(HEAD) refs/heads refs/remotes` ; `origin/HEAD` 제외. track 파싱 "ahead 2, behind 1".

- [ ] Step 1: 테스트 — `list_local_and_remote_with_ahead_behind` (bare 원격 clone, 로컬 커밋 2개 → ahead 2), `head_info_detached`, `head_info_empty_repo` (branch Some("main"), has_commits false), `create_checkout_rename_delete`, `delete_unmerged_requires_force`, `merge_conflict_returns_ok`.
- [ ] Step 2–5.

### Task 8: 원격 (fetch/pull/push)

**Files:** Create `src-tauri/src/git/remote.rs`, `src-tauri/tests/remote.rs`

**Interfaces — Produces:** `fetch(repo, on_line)`, `pull(repo, on_line)` (`git pull --no-rebase`), `push(repo, branch:&str, remote:&str, set_upstream:bool, force:bool, on_line)` (force는 `--force-with-lease`), `outgoing_commits(repo) -> Vec<CommitInfo>` (`@{u}..HEAD`, 업스트림 없으면 원격 기본 브랜치 대비 아니고 전체 로컬 `HEAD --not --remotes`), `remotes(repo) -> Vec<String>`. on_line 은 `FnMut(&str,bool)`; fetch/pull/push는 `--progress`.

- [ ] Step 1: 테스트 (로컬 bare 원격 사용) — `push_sets_upstream`, `outgoing_lists_unpushed`, `fetch_then_pull_brings_remote_commit`, `push_rejected_returns_error`.
- [ ] Step 2–5.

### Task 9: 최근 프로젝트, 감시, Tauri command 연결

**Files:** Create `src-tauri/src/{recent,watcher,state,commands}.rs`, Modify `src-tauri/src/lib.rs`, Test `src-tauri/tests/recent.rs`

**Interfaces — Produces (Tauri commands, 프론트 `api/git.ts`가 1:1 래핑):**
`open_repo(path) -> String /*toplevel*/` (git 저장소 아니면 Err "not a git repository"), `recent_list()`, `recent_remove(path)`, `status`, `commit`, `last_commit_message`, `rollback`, `add_to_vcs`, `delete_unversioned`, `log_load(repo, filter) -> total`, `log_page(repo, start, count) -> LogPage` (load 결과를 state에 캐시), `commit_files(repo, hash)`, `file_content(repo, rev, path)`, `reset`, `checkout_revision`, `branches`, `head_info`, `checkout`, `create_branch`, `delete_branch`, `rename_branch`, `merge`, `fetch`, `pull`, `push`, `outgoing`, `remotes`, `watch_repo(repo)`.
모든 command는 `async` + `tauri::async_runtime::spawn_blocking`. 원격 작업은 줄마다 `git-console` emit, 시작/끝에 `git-op`. 변경 작업(commit, checkout, merge, reset, pull 등) 뒤 `repo-changed` emit.
recent: `fn add(list:&mut Vec<RecentProject>, path)` 중복 제거 후 맨 앞, 20개 컷. watcher: notify recommended watcher, `.git/objects`·`node_modules`·`target` 경로 이벤트 무시, 300ms 디바운스로 `repo-changed`.

- [ ] Step 1: 테스트 — `recent_dedupes_and_caps_at_20`.
- [ ] Step 2–4: 구현, `cargo test` 전체 통과, `cargo clippy` 경고 없음.
- [ ] Step 5: Commit.

### Task 10: 프론트 기반 + Welcome + Commit 툴윈도우

**Files:** Create `src/api/{types,git}.ts`, `src/store.ts`, `src/features/welcome/WelcomeScreen.tsx`, `src/features/commit/*`, `src/components/{ContextMenu,Dialog,Icon}.tsx`

**Interfaces — Produces:** `buildTree(changes: FileChange[]): TreeNode[]` (그룹: "Merge Conflicts", "Changes", "Unversioned Files"; 내부는 디렉터리 노드, 단일 자식 디렉터리 압축 `src/main`), store: `repo`, `changes`, `checked:Set<string>`, `openDiff(req: DiffRequest)` where `DiffRequest = { title, path, leftRev: string|null /*null=없음*/, rightRev: string|null /*null=작업트리*/ }`.

- [ ] Step 1: `buildTree.test.ts` — 그룹 순서, 디렉터리 압축, 그룹 비면 생략.
- [ ] Step 2: 실패 확인 `npx vitest run`.
- [ ] Step 3: 구현: Welcome(최근 목록 + Open… 버튼, 폴더 다이얼로그), Commit 패널(트리+체크박스+색, 메시지, Amend 시 last message 로드, Commit / Commit and Push… — Push는 Task 13 다이얼로그 열기), 우클릭(Show Diff, Rollback 확인, Add to VCS, Delete 확인), 더블클릭 diff, `repo-changed` 시 재조회. 새 파일 기본 체크 해제(Unversioned), 나머지 기본 체크.
- [ ] Step 4: vitest 통과, `npm run build` 성공.
- [ ] Step 5: Commit.

### Task 11: Diff 뷰어

**Files:** Create `src/features/diff/{DiffTabs,DiffView}.tsx`

- [ ] Step 1: 메인 영역 탭(IntelliJ 에디터 탭처럼, 닫기 ×), Monaco DiffEditor readOnly, Darcula 계열 테마 정의(`defineTheme('intellij-dark')` 삽입 `#294436`, 삭제 `#484A4A`, 수정 `#43454A`), 언어는 확장자로 추정, 상단 바: 변경 n개 · ↑↓ 버튼, F7/Shift+F7 이동(`getLineChanges()`), Binary/TooLarge/Missing은 안내 문구.
- [ ] Step 2: `npm run build` 성공, dev에서 수정 파일 diff 확인.
- [ ] Step 3: Commit.

### Task 12: Git Log 패널

**Files:** Create `src/features/log/{LogPanel,GraphCell,CommitDetails}.tsx`

- [ ] Step 1: 좌측 툴바(검색, Branch ▾, User ▾), 가상 스크롤 목록(행 높이 24px, 페이지 200개씩 `log_page`), 컬럼: 그래프(SVG, lane 폭 14px, 8색 팔레트) + 제목 + ref 라벨(Head 노랑 태그, 로컬 초록, 원격 보라, 태그 회색) / 작성자 / 날짜(오늘 HH:mm, 어제, 그 외 yy.MM.dd). 우측 분할: 변경 파일 트리(buildTree 재사용, 체크박스 없음) + 상세. 더블클릭 diff(leftRev=첫 부모 or null, rightRev=hash). 우클릭 메뉴: Copy Revision Number, Checkout Revision(확인), New Branch…, Reset Current Branch to Here…(soft/mixed/hard 선택 대화상자). 검색어가 해시 접두면 해당 행으로 스크롤.
- [ ] Step 2: build 성공, dev에서 그래프·필터 확인.
- [ ] Step 3: Commit.

### Task 13: 브랜치 팝업, Push 대화상자, 알림, 콘솔, 단축키

**Files:** Create `src/features/branches/*`, `src/features/push/PushDialog.tsx`, `src/features/notify/Notifications.tsx`, `src/features/console/ConsolePanel.tsx`, `src/shortcuts.ts`

**Interfaces:** `filterBranches(branches: BranchInfo[], q: string): { local: BranchInfo[]; remote: BranchInfo[] }` (대소문자 무시 부분 일치, 현재 브랜치 맨 위, 나머지 이름순).

- [ ] Step 1: `filterBranches.test.ts` — 필터·정렬·그룹.
- [ ] Step 2: 실패 확인.
- [ ] Step 3: 구현: 툴바/상태바 브랜치 위젯(detached면 짧은 해시, ↑↓ 수), 팝업(검색, + New Branch…, Local/Remote, 항목 hover 서브메뉴 Checkout / New Branch from… / Merge into Current / Rename… / Delete(확인, 미병합 시 force 재확인)), PushDialog(outgoing 목록, 원격 선택, 업스트림 없으면 자동 set-upstream, Force Push 체크 시 확인), Fetch/Update Project(Pull) 버튼, 우하단 balloon 알림(성공 초록, 실패 빨강, 5초 후 사라짐, 실패는 유지), Console 탭(`git-console` 스트림, 에러 빨강), 단축키 등록.
- [ ] Step 4: vitest + build 통과.
- [ ] Step 5: Commit.

### Task 14: 배포 설정, README, 최종 검증

**Files:** Create `.github/workflows/build.yml`, `README.md`; Modify `src-tauri/tauri.conf.json`(bundle targets, 아이콘)

- [ ] Step 1: 워크플로 — matrix macos-latest / windows-latest / ubuntu-22.04, ubuntu는 webkit2gtk-4.1 등 의존성 설치, `tauri-apps/tauri-action`으로 빌드 아티팩트 업로드.
- [ ] Step 2: README(설치·개발·단축키).
- [ ] Step 3: `cargo test`, `npx vitest run`, `npm run tauri build` (macOS .dmg 생성) 확인.
- [ ] Step 4: Commit.
