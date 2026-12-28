# PR Bro

[![CI](https://github.com/toniperic/pr-bro/actions/workflows/ci.yml/badge.svg)](https://github.com/toniperic/pr-bro/actions/workflows/ci.yml) [![Crates.io](https://img.shields.io/crates/v/pr-bro.svg)](https://crates.io/crates/pr-bro) [![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

[![Demo](docs/demo.gif)](https://asciinema.org/a/780716)

Know which PR to review next. PR Bro ranks pull requests by weighted scoring across your GitHub queries, so you always start with the most important review.

## Requirements

- **GitHub Personal Access Token**: 
  - `repo` scope for private repos
  - `public_repo` for public only
- **Platforms**: 
  - macOS (Intel + Apple Silicon)
  - Linux (x64)

## Installation

### Homebrew (macOS)

```bash
brew tap toniperic/tap
brew install pr-bro
```

To upgrade:

```bash
brew upgrade pr-bro
```

### Cargo

```bash
cargo install pr-bro
```

Requires Rust toolchain. Install from [rustup.rs](https://rustup.rs).

### Binary Download

Download pre-built binaries from the [GitHub Releases](https://github.com/toniperic/pr-bro/releases) page. Extract and move to your PATH:

```bash
tar -xzf pr-bro-<version>-<platform>.tar.gz
mv pr-bro /usr/local/bin/
```

## Quick Usage

```bash
pr-bro
```

On first run, PR Bro will prompt you with a series of questions to set up your configuration. It will also ask for your GitHub token interactively. To skip the token prompt, set the `PR_BRO_GH_TOKEN` environment variable.

For the full list of configuration options, see the [Configuration Reference](docs/configuration.md).

Use `pr-bro --help` for all command-line options. Press `?` in the TUI for keyboard shortcuts.

## Features

**Weighted scoring** calculates a single priority number for each PR based on age, approval count, size, labels, draft status, and whether you've reviewed it before, all based on your preferences/configuration. Each parameter can be used to boost or penalize PRs score in any way you see fit.

**Interactive TUI** shows all PRs sorted by score. Navigate with arrow keys or vim bindings. Press `b` to see the score breakdown for any PR. Press `r` to refresh.

**Multiple queries** let you track different PR sets. Each query can override global scoring rules. First-match-wins when a PR appears in multiple queries.

**Snooze PRs** to hide them temporarily. Press `s` to snooze for a custom duration or indefinitely. Snoozed PRs live in a separate tab and don't clutter your main list.

**Score breakdown** shows exactly how a PR's score was calculated. See which factors contributed most. Press `b` on any PR to open the detail view.

**Light and dark themes** adapt to your terminal. PR Bro auto-detects your terminal background and picks the right color palette.

**ETag-based HTTP caching** reduces GitHub API calls. Auto-refresh only fetches if data changed on the server. Manual refresh bypasses in-memory cache.

## Custom keybindings

pr-bro lets you bind extra TUI keys to shell commands that operate on the selected PR. Built-in keys (`j`/`k`/`o`/`s`/`u`/`z`/`Tab`/`r`/`?`/`b`/`x`/`q`/`Ctrl-C`) cannot be rebound.

Add a `keybindings:` list to `~/.config/pr-bro/config.yaml`:

```yaml
keybindings:
  - key: y
    description: Copy PR URL to clipboard
    command: 'printf "%s" "$PR_BRO_URL" | xclip -selection clipboard'
  - key: d
    description: View PR diff (delta)
    command: 'gh pr diff --repo "$PR_BRO_REPO" "$PR_BRO_NUMBER" | delta --paging=always'
    interactive: true
```

`xclip` is for Linux with X11; use `pbcopy` on macOS. The diff example needs `gh` and `delta`.

### Fields

| Field         | Required | Default | Notes |
|---------------|----------|---------|-------|
| `key`         | yes      |         | Single bare key (`a`–`z`, `A`–`Z`, digits, punctuation), function keys (`f1`–`f12`), or names (`enter`, `tab`, `space`, `esc`, `backspace`, `home`, `end`, `pageup`, `pagedown`, `insert`, `delete`, `left`, `right`, `up`, `down`). No modifiers, no chords. Capitals (`S`) mean Shift+key. |
| `description` | yes      |         | Shown in `?` help popup. |
| `command`     | yes      |         | Passed to `sh -c`. |
| `interactive` | no       | `false` | `true` suspends the TUI and attaches the child to the terminal (for tools like `delta`, `vim`, `tig`). `false` spawns detached with `stdin`/`stdout`/`stderr` → `/dev/null`. |

### Environment variables (set on the child)

| Variable         | Source                    |
|------------------|---------------------------|
| `PR_BRO_URL`     | PR HTML URL               |
| `PR_BRO_NUMBER`  | PR number                 |
| `PR_BRO_REPO`    | `owner/name`              |
| `PR_BRO_TITLE`   | PR title                  |
| `PR_BRO_AUTHOR`  | PR author login           |
| `PR_BRO_BRANCH`  | head ref name (may be empty if the PR was not fully enriched due to rate limiting) |

The PR's author controls `PR_BRO_TITLE`, `PR_BRO_BRANCH` and `PR_BRO_AUTHOR`, so treat them as untrusted input. Always double-quote them, and never pass them to `eval` or build a nested `sh -c` string from them. Quoting does not stop a value starting with `-` from being read as an option, so prefer the PR number where you can: `gh pr checkout "$PR_BRO_NUMBER" --repo "$PR_BRO_REPO"` rather than `git checkout "$PR_BRO_BRANCH"`.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for development setup and commit message format.

## License

[MIT](LICENSE)
