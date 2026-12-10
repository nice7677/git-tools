# git-tools 2단계 — 설계

작성일: 2026-12-10 · 1단계 설계: `2026-12-10-intellij-style-git-client-design.md`

## 의도

1단계(Commit / Log / Branches / Diff / Fetch·Pull·Push)에 이어 IntelliJ의 나머지 일상 Git 기능을 넣는다.
사용자는 Claude Code·Codex 작업 중 `git-tools .`로 열어 확인하는 용도로 쓰므로, 충돌 상태나 진행 중인
rebase/cherry-pick을 **이 앱 안에서 끝까지 마무리**할 수 있어야 한다.

## 범위 (사용자 결정: 전부 한 번에)

1. **충돌 해결**: Conflicts 대화상자(파일 목록 + Accept Yours / Accept Theirs / Merge…) + 3-way Merge 창
2. **Rebase**: Branches 팝업 "Rebase Current onto Selected", Update Project 시 Merge/Rebase 선택
3. **Cherry-pick**: Log 우클릭
4. **Revert**: Log 우클릭 (머지 커밋은 첫 부모 기준 `-m 1`)
5. **Stash**: Commit 툴 윈도우의 Stash 탭(목록, 변경 파일, Pop/Apply/Drop/Clear), "Stash Changes…" 대화상자
6. **태그**: Log 우클릭 New Tag…(메시지 있으면 annotated), Branches 팝업 Tags 그룹(Checkout, Push to origin, Delete), Push 대화상자 "Push tags"
7. **Annotate (blame)**: 파일 우클릭 → Annotate 탭(줄마다 해시·작성자·날짜, 오래된 줄일수록 옅게), 줄 클릭 시 Log에서 해당 커밋 선택

공통: 진행 중 작업 배너 — Merge/Rebase/Cherry-pick/Revert 상태일 때 Commit 창 상단에
"Rebasing main onto feature — 2 conflicts [Resolve…] [Continue] [Skip] [Abort]" 형태로 표시.

## 비목표

- Shelve(IntelliJ 전용 개념) — Stash로 대체
- interactive rebase, 줄 단위 부분 커밋, 파일 히스토리, 브랜치 비교 → 3단계
- 원격 태그 삭제

## 결정 사항 (Claude 판단)

- 모든 git 호출에 `GIT_EDITOR=true` — continue/merge 시 편집기 대기로 멈추지 않게.
- 충돌 3-way 내용은 index stage(`:1:` base, `:2:` ours, `:3:` theirs)에서 읽는다. Merge 창의 가운데 초기값은
  `git merge-file -p --diff3`로 만든 결과를 파싱해, 충돌 없는 변경은 자동 적용하고 충돌 구간은 base 내용으로 채운 뒤 강조한다.
  사용자는 충돌마다 Accept Yours / Theirs / Both 또는 직접 편집. Apply 시 결과를 파일에 쓰고 `git add`.
  남은 충돌 구간이 있으면 확인 후 저장.
- "Yours/Theirs" 라벨: merge·cherry-pick·revert는 Yours=현재 브랜치, rebase는 IntelliJ처럼 Yours=upstream(onto), Theirs=적용 중인 커밋.
- cherry-pick·revert 충돌 후 커밋은 merge와 같이 선택 파일을 stage 후 index 전체 커밋(git이 부분 커밋 금지).
  커밋 메시지는 `.git/MERGE_MSG`로 미리 채운다.
- Update Project 대화상자: Merge(기본) / Rebase 선택, 선택은 기억.
- Stash는 `git stash push [-u] [-m msg]`; 목록 diff는 stash 커밋 vs 첫 부모, untracked는 `^3`.
- Annotate는 작업트리 기준(`git blame --porcelain -- path`), 커밋 안 된 줄은 "Not Committed Yet".

## 테스트

Rust 통합 테스트(임시 저장소)로 각 git 동작과 상태 감지, TS 단위 테스트로 diff3 파싱·결과 조립·blame 포맷.
