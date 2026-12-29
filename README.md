# git-tools

**English** · [한국어](README.ko.md)

A desktop Git client that brings IntelliJ IDEA's Git tools and look to a standalone app — for people who liked IntelliJ's Git workflow but no longer use the IDE. Runs on macOS, Windows and Linux. Light and dark themes.

> git-tools is an independent project. It is not affiliated with, endorsed by, or sponsored by JetBrains. IntelliJ IDEA is a trademark of JetBrains s.r.o.

## Features

**Everyday work**
- **Commit tool window** — change tree with per-file checkboxes (only checked files are committed), Amend, Commit and Push, Rollback, Add to VCS
- **Partial commit** — in a working-tree diff, tick individual change blocks or single lines; only those are committed, the rest stays as local changes
- **Diff viewer** — side-by-side or unified, F7 / Shift+F7 to jump between changes
- **Fetch / Update Project / Push** — push dialog lists outgoing commits, optional force-with-lease and push tags; update by merge or rebase
- **Console** — every git command the app runs, with its output
- Picks up file changes automatically

**History**
- **Git Log** — branch graph, filters (text, hash, branch, author), commit details, Checkout Revision, New Branch, Reset (soft / mixed / hard / keep)
- **File History** — "Show History" on a file follows renames and shows the diff at each revision
- **Annotate** — git blame per line; click a line to select its commit in the log
- **Branch compare** — "Compare with '<current>'" shows commits on each side and the file diff

**Branches and history editing**
- **Branches popup** — search, checkout, new branch, merge, rebase onto, rename, delete, ahead/behind counts, tags
- **Cherry-pick / Revert** from the log
- **Interactive rebase** — "Interactively Rebase from Here…": pick, reword, edit, squash, fixup, drop, reorder; no editor ever opens
- **Tags** — create (lightweight or annotated), checkout, merge, push, delete
- **Stash** — stash tab with pop / apply / drop / clear and the stashed diff; optionally include untracked files

**Conflicts**
- **Conflicts dialog** — Accept Yours / Accept Theirs / Merge…, showing what each side did (modified / added / deleted)
- **3-way merge window** — Yours · Result · Theirs; non-conflicting changes are merged automatically, then Accept Yours / Both / Theirs per conflict or edit by hand
- **Operation banner** — during a merge, rebase, cherry-pick or revert: Resolve · Continue · Skip · Abort

## Open from a terminal (`git-tools`)

Handy when you work with an AI coding agent (Claude Code, Codex, …) and want to look at what changed.

1. In the app, choose **Install Command-line Launcher…** (welcome screen, or the project menu in the toolbar).
   - macOS / Linux: installed to `/usr/local/bin/git-tools` when writable, otherwise `~/.local/bin/git-tools`.
   - Windows: installed to `%LOCALAPPDATA%\git-tools\bin\git-tools.cmd` and added to your user PATH.
2. Run it:

```bash
git-tools          # open the repository containing the current directory
git-tools .        # same
git-tools ~/work/api
```

- It returns immediately, so your terminal or agent session never blocks.
- One app instance, **one window per repository**. Asking for a repository that is already open brings its window to the front.
- Works from any subdirectory. Outside a repository it prints an error and exits with status 1.
- If you move the app, install the launcher again.

## Themes

Light is the default. Switch in the project menu (**Theme → Light / Dark / Sync with OS**) or on the welcome screen. The choice applies to all windows and is remembered.

## Keyboard shortcuts (IntelliJ defaults)

| Action | macOS | Windows / Linux |
|---|---|---|
| Commit | ⌘K | Ctrl+K |
| Push | ⇧⌘K | Ctrl+Shift+K |
| Update Project (pull) | ⌘T | Ctrl+T |
| Toggle Commit tool window | ⌘0 | Alt+0 |
| Toggle Git tool window | ⌘9 | Alt+9 |
| Branches popup | ⌃⇧` | Ctrl+Shift+` |
| Show Diff | ⌘D | Ctrl+D |
| Rollback | ⌘⌥Z | Ctrl+Alt+Z |
| Next / previous change | F7 / ⇧F7 | F7 / Shift+F7 |
| Commit from the message box | ⌘Enter | Ctrl+Enter |

## How it works

Built with [Tauri 2](https://tauri.app). The Rust backend runs your installed `git` command, so your SSH keys, credential helper, hooks and GPG signing all keep working. The UI is React + TypeScript; diffs use the Monaco editor, bundled with the app so it works offline.

## Requirements

- `git` 2.30 or newer
- For development: Rust (stable), Node.js 20+, and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) (on Linux, `libwebkit2gtk-4.1-dev` and friends)

## Development

```bash
npm install
npm run tauri dev                                  # run in development mode
npm test                                           # frontend tests (Vitest)
cargo test --manifest-path src-tauri/Cargo.toml    # backend tests
npm run tauri build                                # installer for the current OS
npm run tauri build -- --config src-tauri/tauri.test-build.json  # "git-tools-test": own settings, runs next to the real one
```

Build output goes to `src-tauri/target/release/bundle/`. On GitHub, `.github/workflows/build.yml` builds installers for macOS, Windows and Linux.

## License

[MIT](LICENSE). Third-party components bundled in the app are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
