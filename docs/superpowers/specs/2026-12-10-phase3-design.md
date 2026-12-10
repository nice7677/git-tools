# git-tools 3단계 — 설계

작성일: 2026-12-10 · 이전: `2026-12-10-phase2-design.md`

## 범위 (사용자 결정: 전부, 에이전트 3개 병렬)

| 트랙 | 기능 | 담당 |
|---|---|---|
| A | **Interactive rebase** — Log 우클릭 "Interactively Rebase from Here…", 대화상자에서 pick / reword(새 메시지) / edit / squash / fixup / drop, 순서 변경 | 에이전트 A |
| B | **파일 히스토리** — 파일 우클릭 "Show History"(커밋 목록 + 선택 커밋 diff, rename 추적) · **브랜치 비교** — Branches 팝업 "Compare with '<current>'"(양방향 커밋 목록 + 파일 diff) | 에이전트 B |
| C | **줄 단위 부분 커밋** — 작업트리 diff에서 변경 블록/줄 체크박스, Commit 시 선택한 부분만 커밋 | 에이전트 C |

## 공통 구조 (기반 커밋에서 준비)

- 프론트: `src/extensions.ts`의 `ext` — `logCommitMenu`, `localFileMenu`, `commitFileMenu`, `branchMenu`, `editorTabs`, `overlays`.
  기능은 `src/features/<feature>/register.ts`에서 등록, `src/features/register.ts`에 import 한 줄 추가.
  에디터 탭은 `openDiff({ kind: "<key>", title, path, leftRev: null, rightRev: null, data })`.
- 기능 상태는 기능 폴더의 자체 zustand store, API 래퍼는 `src/api/<feature>.ts`, 타입은 기능 폴더 또는 그 API 파일.
- 백엔드: `src-tauri/src/git/<feature>.rs` + `src-tauri/src/commands_<feature>.rs`(공용 helper `blocking`/`mutate`/`mutate_out`/`remote_op`는 `crate::commands`에서 `pub(crate)`).
  `lib.rs`에는 `pub mod commands_<feature>;`와 `generate_handler!` 항목만 추가.

## 트랙별 결정

- A: 시퀀스 편집기를 대신해 미리 만든 todo 파일을 복사(`GIT_SEQUENCE_EDITOR`). reword는 `pick` + `exec git commit --amend --only -F <msgfile>`로 새 메시지 적용(편집기 없음).
  squash는 git 기본 결합 메시지. merge 커밋이 범위에 있으면 거부. 범위에 root 커밋이 있으면 `--root`. 충돌·edit 정지는 기존 Rebase 배너로 이어짐.
- B: 히스토리는 `git log --follow`, 각 커밋에서 그 시점 경로 표시. 브랜치 비교 파일 diff는 두 브랜치 끝 비교(`git diff a b`).
- C: HEAD 기준 hunk 계산(`git diff HEAD`), 임시 index(`GIT_INDEX_FILE`)에 HEAD tree + 선택 부분 patch를 적용해 커밋, 커밋된 경로의 실제 index는 새 HEAD로 맞춤.
  작업트리는 건드리지 않음 → 선택 안 한 변경은 그대로 남음. 새(Unversioned) 파일·삭제 파일은 파일 단위만.

## 비목표

- interactive rebase 중 줄 단위 편집, 파일 히스토리에서 Annotate 과거 시점(2단계 이월 항목)
