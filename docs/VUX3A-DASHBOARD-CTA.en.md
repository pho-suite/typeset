# VUX-3a — Dashboard empty-state CTA polish

[Tiếng Việt](VUX3A-DASHBOARD-CTA.vi.md) · [Manifest](VUX3A-DASHBOARD-CTA.manifest.json) ·
[R0 Dashboard baseline](VUX0B-DASHBOARD.en.md)

**25 December 2026 — focused actual evidence; integrated gate/CI pending.**
R0's English empty-state image showed “Import proje…” despite ample canvas.
The two existing buttons had to share a cached 200-point allocation.
A response measured after that constraint cannot reserve the missing
intrinsic width. VUX-3a instead measures both regular Craft faces and
their existing spacing before placing the centered row; where each
button fits separately but not together, the same actions stack in
the existing order. The single-action path stays as before. No new action,
handler, token, metadata route or dependency; no change to the header,
rounded table/panes, navigation, palette or project lifecycle.

## Actual focused results

Exact tested candidate `0de207f6bceb07a055d2787116afccd99f710133`,
parent R0 integration candidate `75f222b7a9ff6036421b013ce14ec14e03020c60`.
The historical R0 manifest/evidence is unchanged.

- **24/24** real shell cases: 900×600 and 1920×1080 logical, 100/125/150%,
  EN/VI, light/dark. Both empty CTA labels are fully painted, with the
  real glyph bounds inside their control and clip. The row remains
  centered (≤3 logical points) and the two controls do not overlap.
  EN Import is 102.5 points wide, with the full glyphs about 85 points
  wide (100%); VI Import is about 88.8 points wide. Existing gap: 8 points.
- **24/24** live AccessKit Focus to Import, Craft focus identity
  verified, Shift+Tab/Tab/Shift+Tab traverse the two empty CTAs, Enter
  opens the existing New dialog and pointer Cancel closes it. Import
  is **never activated**; no actual chooser or file import.
- **2/2** synthetic constrained component cases (EN/VI) derive a
  canvas width above each button's measured width and below their
  combined width; both labels paint fully in a vertical stack, then
  switch back to inline layout when widened, without activation.
  These are component cases, not unsupported native window sizes.
- Dashboard R0 regression: **28/28** populated geometry records match
  exactly (588 controls), **8/8** selection/sort/tag/search/New-Cancel
  pointer flows and **4/4** dirty retained Resume. All expected
  registry/source/session invariants hold, including only permitted
  active-record timestamp refresh on Resume.
- Two new Rust tests passed (4.14 s), R0 geometry test passed (3.17 s),
  UI inventory 469; full workspace strict Clippy passed (22.44 s).

## Matched captures

32/32 actual renderer after captures have the same case IDs and physical
dimensions as R0, 6.58 s. All **28 nonempty control geometries are
unchanged**; the four empty records differ only in the measured empty
New button's position. Exact pixel comparison, before versus after:

| Pair group | Count | Actual difference |
|---|---:|---|
| Exact RGBA equal | 20 | No pixel changed |
| Below-threshold noise | 4 | 7 pixels total changed; max channel delta 1 |
| Empty CTA | 4 | EN x453–660, y299–322; VI x465–649, y299–322 only |
| Wide populated | 4 | Dynamic synthetic path glyphs only; identical control geometry |

For the four empty pairs the >40-channel-delta counts are EN dark
1131 / light 1101 and VI dark 811 / light 765. All pixels that differ
are confined to the CTA row above. The EN empty screenshot now shows
the complete localized label **“Import project…”**. The four wide
populated images differ only in the synthetic TempDir path text,
not structural UI: x930–1282 within row text bands y240–252,
292–304 and 344–356. The renderer's normal comparison threshold is
absolute channel delta >40. This is matched-case evidence, not a
pixel-identical claim for dynamic path text.

Ordinary snapshot filter: **22/22** passed (11 engine, 11 UI) with
`REQUIRE_SNAPSHOTS=1`, `UPDATE_SNAPSHOTS` unset. No golden updates
or new reference images.

[Manifest](VUX3A-DASHBOARD-CTA.manifest.json) preserves matched case IDs,
before/after image and metadata hashes, actual pixel bounds/counts,
focused glyph geometry and run-log hashes. Raw images/logs remain
private in ignored targets. The exact R0 manifest hash is unchanged.

Reproduce on the recorded candidate or its unchanged integration with
a fresh private `TMPDIR` and the [R0 capture procedure](VUX0B-DASHBOARD.en.md):

```sh
cargo test --workspace vux3a_dashboard_cta -- --nocapture --test-threads=1
cargo test --workspace vux0b4_dashboard_geometry_and_interactions -- --nocapture --test-threads=1
cargo clippy --workspace --all-targets -- -D warnings
# With fresh private VUX0B4_DASHBOARD_PICTURES and REQUIRE_SNAPSHOTS=1:
cargo test --workspace vux0b4_dashboard_pictures -- --ignored --nocapture --test-threads=1
cargo test --workspace snapshot -- --nocapture --test-threads=1
```

This is a narrowly scoped polish of measured text fit, not broad design
or native acceptance. No real projects/import/network/compile, actual
WM, native accessibility or IME checks. Full integrated review/gate/CI
and other Dashboard enhancements remain separate.
