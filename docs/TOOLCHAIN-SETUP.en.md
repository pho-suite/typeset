# Installing missing compilers (Typst, TinyTeX, biber)

**Tiếng Việt:** [TOOLCHAIN-SETUP.vi.md](TOOLCHAIN-SETUP.vi.md)

**Updated:** 2026-11-29. **Status:** done for Linux (x86_64, aarch64), tested with a real install on
Linux x86_64; macOS has manifest entries but is untested; Windows not done. When a machine lacks
`typst` or TeX, PHO Typeset can download the official release into the user's folder after the user
reviews and confirms. Code: `crates/setup`, commands `toolchain.setup.*` in `crates/engine`, the
**Install compilers** dialog in `crates/ui-egui/src/setup_view.rs`, `pho-typeset-cli setup`.

## 1. Immutable boundaries

- TeX and Typst remain **external programs**: download official releases into the user's folder and
  run them as separate processes. Never bundle, link or read their GPL source.
- **Nothing is downloaded** before a confirmation screen states: component, version, URL, download
  size, estimated size after install, SHA-256, install folder, licence. Each confirmation covers
  one component only. The engine refuses `toolchain.setup.install` without `"confirmed": true`;
  the CLI asks `[y/N]` or requires `--yes`.
- Every downloaded file is **SHA-256 checked before unpacking or running**. Wrong checksum or size
  deletes it, reports an error and never retries silently.
- Never runs download scripts from the network (`curl … | sh`, `install-unix.sh`). Only downloads
  archives and unpacks them in Rust.
- Per-user install, **no sudo/admin**, no changes to `PATH`, shell rc or registry.
- Never overwrites existing installs: an existing destination folder not created by PHO Typeset is
  refused.
- Never builds after installing; builds still need confirmation as before. No building while
  installing.

## 2. Components

| Component | Source | File (Linux x86_64) | Download | Installed (measured) | Time (measured) | For |
|---|---|---|---|---|---|---|
| **Typst 0.15.1** | `github.com/typst/typst/releases` | `typst-x86_64-unknown-linux-musl.tar.xz` | 17.5 MB | 56 MB | 29 s | `.typ` documents |
| **TinyTeX-1 v2026.11** | `github.com/rstudio/tinytex-releases/releases` | `TinyTeX-1-linux-x86_64-v2026.11.tar.xz` | 53.6 MB | 208 MB | 114 s | pdfLaTeX, XeLaTeX, LuaLaTeX, latexmk, BibTeX, `tlmgr` |
| **biber + biblatex** (after TinyTeX) | CTAN through TinyTeX's `tlmgr` | TeX Live packages | ≈ 33 MB | +33 MB | 28 s | BibLaTeX documents |

Times measured on this machine on 2026-11-29, mostly download time; a faster network is shorter.

- **Typst** is one binary (the musl build runs on any Linux). Licence Apache-2.0.
- **TinyTeX-1** is a trimmed TeX Live, about 95 common packages, including `latexmk`, `xetex`,
  `luatex`, `fontspec`, `unicode-math`, `hyperref`, `bibtex`. It has no `biber` or `biblatex`.
- **biber** runs TinyTeX's `tlmgr` in three steps, all shown on the confirmation screen:
  `tlmgr option repository https://mirror.ctan.org/systems/texlive/tlnet` (TinyTeX defaults to its
  own mirror `tlnet.yihui.org`; PHO Typeset switches to the official CTAN redirect),
  `tlmgr update --self` (an older TinyTeX refuses to install packages until `tlmgr` updates
  itself), then `tlmgr install biber biblatex`. `tlmgr` checks each package's checksum against
  `texlive.tlpdb` (and the tlpdb's GPG signature when the machine has `gpg`). `tlmgr` needs
  `perl`.
- TinyTeX is only offered when **no TeX engine is found**; biber only when the TeX in use is the
  TinyTeX in `~/.TinyTeX`. With a system TeX Live missing biber: point to their package manager,
  never mix two distributions.
- **TinyTeX-0** (infrastructure only, needs packages before it can build) and full **TinyTeX**
  (152 MB download) are not offered.

## 3. Checksums

Typst and TinyTeX publish no separate checksum or signature file; GitHub publishes a SHA-256
(`digest`) for each release file. Version, URL, size and SHA-256 are **pinned in code**
(`crates/setup/src/manifest.rs`), so a release replaced after review is still detected. Changing
the version is a separate change: `scripts/toolchain-manifest.sh [TYPST_TAG] [TINYTEX_TAG]` prints
the size and `digest` from GitHub for the reviewer to compare. There is no "latest release" mode
that reads checksums at runtime.

## 4. Install locations and how they are found

| | Typst | TinyTeX |
|---|---|---|
| Linux | `$XDG_DATA_HOME/pho-typeset/tools/typst/` (default `~/.local/share/…`) | `~/.TinyTeX` |
| macOS | `~/Library/Application Support/pho-typeset/tools/typst/` | `~/.TinyTeX` |
| Windows (not done) | `%LOCALAPPDATA%\pho-typeset\tools\typst\` | `%LOCALAPPDATA%\pho-typeset\tools\TinyTeX` |

- `find_program` (`crates/build`) searches in order: `PATH`, system folders, then the Typst folder
  above and `~/.TinyTeX/bin/<platform>`. A user-installed copy always wins over the one PHO Typeset
  downloaded.
- When building LaTeX, the selected program's folder goes first in the child process's `PATH`, so
  `latexmk` calls pdfLaTeX/biber from the **same** distribution even when it is not on `PATH`.
- **Atomic** install: download and unpack into `.pho-typeset-setup-*` next to the destination, then
  `rename`. Cancel or error deletes the temp folder; the destination is never half-written. If the
  post-install check fails, the new copy is deleted and the old one restored.
- Each install writes `pho-typeset-install.json` (component, version, URL, SHA-256, timestamp). Only
  a folder with this file may be overwritten. Uninstall: delete the folder.

## 5. Safe download and unpack

- Download with `curl -q --fail --location --proto =https --proto-redir =https --tlsv1.2
  --max-filesize <size> …` (`-q` ignores `~/.curlrc`). `http` only for `127.0.0.1`/`localhost`
  (test server). `curl` runs in its own process group; **Cancel** kills the whole group.
- Progress: downloaded bytes against the manifest; unpacking against the estimated size.
- Network loss (curl exit codes 6, 7, 28, 35, 56) → “could not connect to github.com…”. No `curl` →
  asks for `curl`. HTTP error → curl's message.
- SHA-256 with the `sha2` crate, before any unpacking step.
- `.tar.xz` unpacked entry by entry with `tar` + `lzma-rust2` (not `tar`'s `unpack`), stripping the
  archive's root folder:
  - refuses absolute paths and `..`;
  - symlinks must be relative, may only start with `..` and must not escape the install folder
    (resolved from the real folder containing them); hardlinks only to already unpacked regular
    files; devices and FIFOs refused; directories traversed through symlinks must still stay inside
    the install folder;
  - strips setuid/setgid/sticky: files are `0o755` if executable, else `0o644`;
  - limit 4 × estimated size and 200,000 entries.
- After install, runs `--version` of the installed program (`typst` must print the exact version;
  `pdflatex` must print `pdfTeX`; `biber` must print `biber`) before reporting done.

## 6. UI and CLI

**App** — **Install compilers** dialog (`dialogs::AppDialog::Setup`, `craft-ui`, strings through
`i18n::t`):

- Entry: **Help → Install compilers…** (on the dashboard and in the editor). A build failing for
  missing Typst (`NoTypst`) or missing TeX (`NoEngine`) opens that component's confirmation screen
  directly.
- List: Typst / TeX / biber with **Installed** or **Missing**, path or version and download size, or
  the reason it is not offered. **Close** gets focus.
- Confirmation: Source, download size, size after install, SHA-256, install folder, licence
  (selectable and copyable). **Back** gets focus; **Download and install** is the primary button.
- Installing: step (Downloading, Checking SHA-256, Unpacking, Running tlmgr, Checking the installed
  program) and MB through a live region, progress bar, **Cancel**. Closing the dialog (Esc, ×) also
  cancels the install.
- Done: the toolchain is detected again, the version is reported; errors show in the dialog (live
  region).
- Tests: `install_compilers_lists_then_confirms_with_the_exact_download`,
  `install_progress_is_announced`, snapshots `setup-list-dark`, `setup-confirm-light`.

**CLI** `pho-typeset-cli setup`:

- `setup` — Typst / TeX / biber: where installed, or the command to install, or the reason. Does not
  download.
- `setup typst|tinytex|biber` — prints the confirmation information then asks `[y/N]`; `--yes` skips
  the question; without a terminal and without `--yes` it refuses. `--json` prints the plan and
  result. Ctrl+C cancels cleanly (code 130).

## 7. Testing

- No network needed (`cargo test -p pho-typeset-setup`): HTTP server on `127.0.0.1`; install succeeds
  and overwrites its own copy; refuses a foreign folder; wrong checksum (nothing unpacked);
  missing/extra bytes; cancel during download (stops < 3 s, leaves nothing); closed port → offline;
  404; unexpected `http` URL; post-install check failure; hostile archive (`..`, absolute, symlink
  outside, `a/..` symlink, hardlink outside, FIFO); internal symlinks and hardlinks as in TinyTeX;
  over size limits; `plan` for each situation.
- Real (manual, needs network ≈ 100 MB):
  `TYPESETCRAFT_SETUP_DIR=<empty folder> cargo test -p pho-typeset-setup --test real_install -- --ignored --nocapture`
  installs TinyTeX-1 into `<folder>/.TinyTeX`, builds `sample/hello` and `sample/bibliography`, adds
  biber and builds a BibLaTeX document — using TinyTeX alone. Passed on 2026-11-29. Typst was
  installed for real with `pho-typeset-cli setup typst --yes` and built `sample/typst`.

## 8. Platforms

- **Linux** (x86_64, aarch64): done.
- **macOS**: the manifest has Typst `*-apple-darwin` and `TinyTeX-1-darwin`; not tested on a real
  machine. `curl` sets no quarantine flag, so Gatekeeper does not block it.
- **Windows**: not done. Typst is `.zip` (needs the `zip` crate); TinyTeX-1 for Windows is a
  self-extracting `.exe` — running it means running a downloaded file, needs a separate decision;
  cancelling the whole process tree needs a Job Object.
