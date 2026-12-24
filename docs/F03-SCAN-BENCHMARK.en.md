# F03: project scan benchmark (measurement protocol)

[Tiếng Việt](F03-SCAN-BENCHMARK.vi.md) · [UI plan](UI-PLAN.en.md)

**Protocol and results, 2026-12-24.** Source baseline `7402403a5b41c4ca3eef1863450077ab0593c5b6`
(PR48 main). Measurement-only R0; local results recorded below. Do not raise the scan cap, move the scanner to a
worker, or alter a source/recovery path in this task.

## What is measured

Use the existing ignored `crates/project/src/lib.rs::tests::scan_timing` test **without changes**.
Each independent invocation creates a fresh temporary project for each of 100, 1,000 and 3,900
tiny `.tex` filler files in `sections/` plus one `main.tex` (actual totals **101, 1,001, 3,901**).
Creation/deletion, cargo build and process startup are not inside its two timers. They time
`Project::open` (including main-file discovery, scan and config work) and `Project::refresh_files`
on that object, respectively. The first open is immediately after file creation; the refresh
runs immediately after opening. These are **warm after creation**, not cold-cache or
representative network/slow-device tests. No project/session/UI preflight, fingerprint or
window responsiveness can be inferred directly.

The hard limit is **4,000 included files**, not 4,000 fillers: the guard in `walk` fires
before appending another file when `files.len() >= 4000`. Existing
`scan_limit_is_an_error_not_a_partial_file_list` covers the 13-level/depth rejection and a
4,000-entry list followed by another file. A separate ephemeral on-disk test should verify
a real project at 3,999 fillers + main: open and refresh both succeed with exactly 4,000 entries;
add a single filler: both return `ProjectError::ScanLimit` and the existing project's exact path/relative/kind tuple list remains
unchanged. Only that isolated synthetic tree is mutated; no cap increase.

## Reproducible procedure (Linux)

1. With owner-authorized isolated worktree at the reviewed source, wait for both other Cargo
   targets and their compiles/tests to be idle. Confirm actual mount types with
   `findmnt -n -T <private-fixture-parent> -o TARGET,FSTYPE`: use the project's local NTFS volume
   (not a hidden user project, use a temporary subdirectory under ignored `target/`) and
   `/dev/shm` only if it is tmpfs. Do not force caches, mounts or background activity, use
   root/sudo, run in any source document directory, or read the user's actual project files.
2. Prepare a single release test executable:
   `CARGO_TARGET_DIR=<isolated-release-target> cargo test --release --locked --offline -p pho-typeset-project --lib --no-run --message-format=json -j1`.
   Select the `compiler-artifact` for target `pho_typeset_project` with `profile.test=true`
   and its non-null `executable`; save the cargo log. Record the base SHA, test binary SHA-256,
   rustc/cargo versions, kernel and CPU/threads, mount types and ambient system load.
3. Only use the preverified private ignored target protocol directory as the NTFS fixture/output parent. On each filesystem, use a new private temporary parent (created with `mkdtemp` or
   `tempfile.TemporaryDirectory`; verify current UID and mode 0700). Run
   `TMPDIR=<that-parent> <test-executable> tests::scan_timing --exact --ignored --nocapture --test-threads=1`
   once for warm-up and **20 measured invocations**. Alternate NTFS→tmpfs then tmpfs→NTFS;
   all three timing sizes appear once per invocation. Use a fresh test-generated tree every time,
   do not persist fixtures, and do not discard slow samples. Record full stdout/stderr (including partial output if a timeout occurs); reject a
   failed test, missing/duplicate row, invalid units, or an incomplete comparison rather than
   silently reporting partial values. Timing output labels the *filler* count.
4. Convert Rust Duration units to milliseconds; for each filesystem/actual file count/metric,
   sort the 20 measured durations. Nearest-rank percentile is the value at one-based
   rank `ceil(p × n)` (p50 = 10th, p95 = 19th at n=20). Retain warm-up separately in raw CSV;
   record n, min, max, p50, p95 without arbitrary trimming. Run the separate cap test after timing
   and preserve its output on both filesystems; remove only the ephemeral test source and
   owned fixture parents afterwards. Neither test changes production files, limits or setup.
5. Results go in this report (paired EN/VI) with source SHA, procedure and exact evidence,
   plus the measurement decision. If facts differ from this protocol, disclose actual n,
   filesystem and conditions; don't relabel tmpfs as disk. Keep only synthetic evidence under
   ignored local target and no user paths, projects, credentials or raw private logs in Git.

## Results / decision (2026-12-24)

**Measured:** original source `7402403a5b41c4ca3eef1863450077ab0593c5b6`; release
`cargo test --no-run --locked --offline -j1` on this local Linux machine, Rust/cargo 1.99.1,
kernel 7.2.15-76070215-generic x86_64, AMD Ryzen 5 5600H with 12 logical CPUs, about
15 GiB of RAM visible. Mounts confirmed: `/mnt/data` NTFS3 on the local NVMe volume,
`/dev/shm` tmpfs. The other project build/test targets were idle for compilation and
measurement; ambient machine activity was not controlled (1/5/15-minute load averages
2.13/2.47/2.90 before and 2.20/2.47/2.89 after). The 20 alternating measured invocations
per filesystem and one prior warm-up per filesystem completed successfully, plus both
real cap tests. Timings are milliseconds; each cell lists **min / p50 / p95 / max**,
rounded to 0.001 ms. All 20 raw samples per row were retained, with independent
nearest-rank recomputation from the CSV.

| Filesystem | Total included files | n | Open min / p50 / p95 / max (ms) | Refresh min / p50 / p95 / max (ms) |
|---|---:|---:|---|---|
| NTFS3 | 101 | 20 | 0.931 / 0.974 / 1.075 / 1.255 | 0.166 / 0.172 / 0.226 / 0.567 |
| NTFS3 | 1,001 | 20 | 8.948 / 9.269 / 9.528 / 9.575 | 1.263 / 1.377 / 1.533 / 1.536 |
| NTFS3 | 3,901 | 20 | 35.885 / 36.142 / 37.345 / 37.509 | 6.002 / 6.086 / 6.566 / 7.812 |
| tmpfs | 101 | 20 | 0.800 / 0.814 / 0.929 / 1.053 | 0.125 / 0.128 / 0.165 / 0.220 |
| tmpfs | 1,001 | 20 | 7.479 / 7.762 / 8.227 / 8.339 | 0.820 / 0.859 / 0.918 / 0.938 |
| tmpfs | 3,901 | 20 | 29.705 / 30.382 / 31.930 / 32.696 | 3.364 / 3.707 / 4.033 / 4.319 |

**Actual cap boundary:** one test passed on NTFS3 and one on tmpfs. 3,999 fillers + main:
open and refresh returned exactly 4,000 included files. With the 4,001st file both returned
`ScanLimit`; the previous ordered path/relative/kind tuples were exactly unchanged.
The temporary integration-test source and generated trees were removed; production
and persistent test code, dependencies, and cap remain unchanged.

**Evidence:** 120 measured rows (three sizes × 20 × two filesystems), six warm-up rows,
42 timing invocation logs and two cap logs. Local-only synthetic outputs are in ignored
`target/dot-f03-protocol-n8aucd4h/run-02/` (CSV, summary, machine metadata, individual logs).
The first attempt was an uncounted warm-up, not a measured trial: the strict parser rejected
the libtest prefix on the first printed row. The raw attempt was preserved in `run-01/`;
only the parser's exact prefix recognition changed, with missing and duplicate rows still
rejected and verified against that raw log. Both release test binaries remained identical.
A new complete comparison started with fresh warm-ups; no sample discarded within the
reported run. Runner SHA-256 `7da97f8aa3091f162b6b43152543c631da48799fd030121caefbbd7f6cffaa2a`;
timing executable `8d293d532ae3457949790ca04038ccd1543e8910fa5accb4718732f9a4bb85bc`;
cap executable `5de5a2f9a0ed6334f514419ba5477178522daa9a3ed8cd4f090141906ce1dfc7`;
CSV `0451194b98527d894bdf64bb5580d40d58a38675c3088dbef478be9bc2c5bc1f`;
summary `a57959ca01d782a5d0f078f43e6f9eb4533dcb6a8130272703f70979b6a381dd`.
The machine profile and hashes identify this run; they do not assert cross-platform equivalence.

**Decision:** complete this measurement-only scope; keep the existing cap and scanner. On
near-cap NTFS3, observed opening p95 ≈37.3 ms (about 2.2 intervals of a 60 Hz display),
refresh p95 ≈6.6 ms; on tmpfs ≈31.9/4.0 ms respectively. That justifies separately
measuring the actual UI-thread open/resume path and repeated F01 fingerprint scans with
synthetic project fixtures before choosing any asynchronous/cancellable redesign; the
two isolated project timers alone do not establish an editor hitch. A truly slow filesystem
or network-share test, cold-cache behavior and native UI performance remain **not measured**.
If a later optimization touching `crates/project` or trust boundaries proves worthwhile,
make it a distinct approved R2 threat-review/negative-test PR. No optimization or cap increase
is authorized by these numbers.
