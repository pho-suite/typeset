# R2 — distinguish actual dirty external change from a local edit

[Tiếng Việt](R2-EXTERNAL-WARNING.vi.md) · [UI plan](UI-PLAN.en.md) · [Security](SECURITY.en.md) · [Historical Search R0](VUX4-SEARCH-R0.en.md)

**25 December 2026 — approved R2 scope, focused actual checks passed; integrated gate, independent review and maintainer approval/merge pending.** Audited main `2a415abd5fff44ededacefd20c9f80f85e79d425`; regression-first harness `8ed62fbf27ecebb4948d02b23f663e7c4622070a`; exact tested candidate `ec3cfe5c0b0bbf8e6f2478569362a371671cda49`, tree `07b19fc64bb7195522c3786ff6467a670f496e13`. No dependency, build trust, persisted format, Search runtime, Save/recovery/merge route or golden changes.

## Cause and bounded correction

The historical synthetic VUX4 Search R0 showed a dirty-file error toast covering the tail result in 8/8 real interactions, despite unchanged disk bytes. Engine `file.external_status` compared the current buffer with readable disk for its public `changed` flag. A typical unsaved edit therefore appeared changed; the UI treated it as external divergence and could consume the notification identity before a real later conflict.

Retain `changed` exactly; add an explicit boolean `dirty_conflict` computed on the **same** successfully checked readable disk sample: dirty and disk differs from both `original` and current text. No extra disk read. Only the existing dirty-and-changed UI branch suppresses the warning and clears dedup when the row explicitly has all five typed bool flags: dirty=true, changed=true, deleted=false, unreadable=false, dirty_conflict=false. Missing, null, string, numeric, container, or contradictory flags keep the legacy branch behavior. Dirty deletion is still handled first; known baseline return or disk convergence clears the notification identity without acknowledging Save or modifying document state.

| Readable disk state for dirty buffer | Legacy changed | New dirty_conflict | Existing UI route |
|---|---:|---:|---|
| Equals original, differs from unsaved buffer | true | false | No external warning |
| Differs from both original and unsaved buffer | true | true | Actual external warning once, no overwrite |
| Equals unsaved buffer, even if different from original | false | false | No conflict warning; still dirty until explicit Save |

For clean tabs `changed` still drives the existing checked clean reload. Failed/unavailable status does not clear outstanding dedup. Missing/non-file paths retain the existing deleted classification (including a directory, FIFO or dangling link); if the path is a file but canonical identity/read/UTF-8/size is unavailable, the unreadable flag remains. Neither false conflict nor unreadability establishes safe write permission. Save's checked original/current comparison and CAS, explicit conflict resolution, recovery and three-way merge baseline are not changed.

## Acceptance and actual verification

- **RED:** exact test-only harness, three engine tests failed on absent new typed field (legacy changed remained true for a memory-only edit); actual production UI poll failed precisely on false warning after confirming the unchanged source/revision. Exit 101, 0/4 passed.
- **GREEN:** 3/3 engine + 2/2 UI focused tests passed. Real dirty-memory poll has no toast/dedup; hidden clean reload updates revision, subsequent real divergence warns once, baseline return then divergence rewarns, convergence clears dedup but stays dirty. Real toast paint and synthetic AccessKit announcement both observed in settled editor frames; unavailable command status retains the real notification identity. Existing deletion branch warns. Invalid UTF-8, oversize, directory, Linux FIFO, Unix dangling and external-target symlink tests preserve buffer, original, dirty, revision and applicable disk/sentinel bytes; no new special-file read or source write.
- Recovery restoration and merge apply retain the correct original baseline; later divergent disk is still refused by actual explicit Save, clean reload/save update baseline by existing routes only. 12/12 old safety tests (clean reload, real dirty conflict, stale conflicts, merge, crash drafts and exact checked Save) passed.
- Existing Search engine 3/3 + UI 1/1 passed. Current live VUX4 Search tests: 3/3 passed, 1 explicit ignored raster (27.47 s); 28 geometry + 8 full controls + 2 disabled cases, and 16/16 R1 Code backend/locale/theme/viewport pointer focus cases. Unchanged-disk dirty fixtures now have **0/8** tail toast obstructions; all 8 same/cross-file control cases and 16/16 R1 focus cases synchronize correctly, source/disk/PDF guards unchanged. Existing historical R0/R1 manifests and raw captures are not rewritten; no new GPU/raster run.
- Strict workspace all-target Clippy passed (19.54 s). Exact inventory: engine 375, UI 494. All focused/old filters combined: 24 passed, 0 failed, 1 explicitly ignored raster. No native WM, IME, screen-reader, filesystem cross-OS or package acceptance claimed.

The UI harness intermediate runs surfaced a first-frame AT sizing observation and explicit non-raster texture-delta disposal requirement; final real repeated-frame paint/AT check passed without changing the notification route.

## Four-question threat check

1. **Input:** source bytes, saved baseline, current dirty content, disk sample/path and structured status flags are untrusted. Memory-only text must not mask later real external edits.
2. **Boundary:** reuse current file check, exact canonical path check, 8 MiB bounded UTF-8 read and same sample. No additional reads, external source, command/dependency/rights or networking. Preserve existing unreadable, missing/non-file and clean reload guards; no new TOCTOU or atomicity guarantee. Ambiguous/malformed status never authorizes suppression of the old dirty-change warning.
3. **Data:** status is read-only; UI dirty branch only changes toast/dedup. Neither original, source bytes, revision nor dirty state changes by polling dirty tabs, and failure/unknown status never authorizes Save. Clean reload and deletion handling remain existing checked routes. User resolution of a conflict still needs original/current/explicit snapshot and existing CAS.
4. **Tests:** red reproduction; actual typed-flag compatibility, engine baseline/recovery/merge, stale Save, bounded-read and path negatives, real editor poll/paint/synthetic AT dedup, old safety + existing Search and live R0/R1 cases. Native and complete integrated gate remain separate.

## Traceability, retest and rollback

The hashes attest exact private logs, not user files or secret paths; only synthetic fixtures were used. The red test-only and green runtime/test SHAs are recorded above. Intermediate diagnostic log hashes: `7b3926d` focused `977f5e4fe03218b27d2bdc47ac86a007394034170cc45f3a09db2dc1088c21ec` (4,062 bytes, first-frame AT observation); `36dc8d3` focused `968eeaafc94efaf77bebf0312bb34159b13f7b7ecb293b3d78da01c3ef59dfc9` (3,852 bytes, texture disposal guard). These were not final passes.

| Run | SHA-256 | Bytes |
|---|---|---:|
| Regression-first RED (8ed62fb) | `d6f370b0d8e5a532d9d7b17fdfb49f6dfcbf5769df7767d393a87955c41a3bcf` | 6,115 |
| Focused GREEN (ec3cfe5) | `a7d3aac520d09d40c4d433aaa082aeea52fe6e379814c1020b97521cb39fd739` | 3,268 |
| Old safety | `8502e63ca3058449fc0bbbddedc10beb2756e0be684e415bf7bb2f0c04c7aee4` | 33,038 |
| Existing Search | `73b3c20f5c51bfa0ecbe3d9441932bdbabde19a0e603df225ed66867d1977a11` | 2,929 |
| Live Search R0/R1 | `60ef1de1ae55b89f95c87693949c02079953376e9d037240959ce5e831b20b06` | 548,144 |
| Strict Clippy | `dd82bf7e6296d7027dada7f74600e43a7672fcaa168c9362c1da68f117d5c63a` | 1,669 |
| Inventory | `56390eb92a93ef7407708e14e7d016cfea843f0f13e77a6ff7baeb1b6321c579` | 80,125 |

Use a private temporary directory, `REQUIRE_SNAPSHOTS=1`, no `UPDATE_SNAPSHOTS`, offline serial workspace features:

```sh
cargo test --workspace --lib --locked --offline -j1 r2_external_warning -- --test-threads=1 --nocapture
cargo test --workspace --lib --locked --offline -j1 project_search -- --test-threads=1 --nocapture
cargo test --workspace --lib --locked --offline -j1 vux4_search -- --test-threads=1 --nocapture
cargo clippy --workspace --all-targets --locked --offline -j1 -- -D warnings
```

Rollback is one scoped R2 change (producer, consumer, associated tests/docs). The additive field has no persisted schema or data migration; reverting restores the prior warning behavior, not new source-write authority. Legacy missing-field fallback remains conservative during integration. Complete integrated gate, separate review and maintainer approval/merge per Secure SDLC are still required.
