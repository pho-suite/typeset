# VUX-4 — Review sidebar R0

[Tiếng Việt](VUX4-REVIEW-R0.vi.md) · [Manifest](VUX4-REVIEW-R0.manifest.json) ·
[Visual roadmap](OVERLEAF-UX-ROADMAP.en.md)

**25 December 2026 — actual test-only baseline, not native acceptance.**
Audited main `bc7ec55fd465d6fea681c3c4f3425e0be4f24b99` (PR81),
exact tested harness `1761c26380868378d32532f7addd25e6e141c76a`.
The current Review sidebar was exercised in the actual Code LineEditor/split
workspace with synthetic integrated chrome and a locally generated one-page
PDF. No Review runtime, geometry/style, dependency, format, source save
or network change is included. The owner prefers the existing rounded,
visually separate Typeset panes and logo-aligned palette.

## Geometry and actual paint

| Group | Matrix | Measured |
|---|---|---:|
| Compact selected legacy review | 900×600, 1024×768 × EN/VI × light/dark × 100/125/150% | 24 |
| Wide selected legacy review | 1920×1080 × EN/VI × light/dark × 100% | 4 |
| Existing actual interaction paths | 900×600 and 1920×1080, EN/VI, light/dark at 100%; each legacy and versioned | 8+8 |

All **280/280** core controls across 28 geometries are registered, fully
visible, enabled and center-reachable. The real Manage–Refresh gap is
8 logical points; all 28 show the complete Manage comments, Go to comment,
Accept suggestion and Reject suggestion button labels in actual paint,
not just full AT labels. Scope/status, rail/Hide and the selected row
also fit. The probe matches the current pass's registered widget,
global transform and clipped interaction rect to the actual AccessKit
identity. Unknown mappings are **not** classified as clipping. The
physical input helper also requires the real response's hover state,
not just geometry, before clicking.

Of 140 observed list rows, 128 are fully visible and 12 (900×600 cases)
are clipped at the final row of the bounded list, but all 140 centers
are reachable. Selected-row text is intentionally ellipsized in 12/28
compact cases: accessible names stay full, the row's existing tooltip
route remains; the test does not claim tooltip paint/assistive-device
acceptance. Quoted text and Diff labels paint fully in 28/28; the
Replies label initially paints fully in 16/28. **4/4 compact 100%
interaction cases** use the actual wheel inside Review detail to
reach Replies and scroll back to the Accept target; all four wide
cases already show Replies. This is a working scroll viewport,
not a claim that every detail row simultaneously fits without scrolling,
nor proof of wheel behavior at additional scales.

## Actual local guards and routes

All eight locale/theme/size paths exercise both formats independently
on disposable synthetic fixtures:

- Real physical filter openers; dropdown options exercised by actual
  AccessKit actions (registered-widget geometry unknown, not pointer
  successes). This file/Whole project and All/Unresolved/Resolved
  produce the expected membership. A reordered private legacy list
  retains the exact selected identity after actual Refresh.
- In legacy mode two duplicate identities have distinct rendered row
  node IDs but the ambiguous selected detail refuses Go to and has no
  Accept. The `../outside.tex` anchor disables Go to/Accept, and an AT
  activation attempt does not edit, navigate or publish metadata.
  The synthetic outside file remains byte-identical.
- Actual legacy Unicode jump: Option+Space with nonbreaking-space
  text is inert on this host (the existing guard), then focused Enter
  goes to the exact character offset in the other file without leaking
  text. Versions exercise the real physical Go to route with the exact
  checked character anchor.
- Both formats use actual hovered physical Accept → dirty pending
  buffer → Undo and Reject. Accept never publishes source; Undo
  restores the prior buffer and complete proposal row, Reject changes
  only the expected local decision/resolved metadata. The versioned
  fixture uses an actual LineEditor Shift+Right selection and the
  existing checked local Manage→Upgrade→Re-anchor→Confirm route,
  **only** for disposable local fixture setup. Exact original legacy
  backup bytes remain present throughout, and whole versioned rows
  compare exactly except the expected Reject fields.
- All presentation, filter, disabled-action, scroll and refresh
  assertions preserve expected document text, dirty flags, revision
  and metadata bytes; source-tree paths, file types and all bytes
  (including PDF) are compared recursively. No compiler, provider,
  export/import chooser, publication, actual user feedback or source
  save. Recovery/test registry are in the private test temporary base.

One focused Rust test passed (20.51 s; 483 UI tests filtered). Full
workspace strict Clippy passed (14.37 s).

## Actual raster

32/32 actual renderer captures with verified physical dimensions
(14.95 s, 483 UI tests filtered), `REQUIRE_SNAPSHOTS=1` and no
`UPDATE_SNAPSHOTS`. No golden updates.

| Review state | Geometry | Cases |
|---|---|---:|
| Legacy no comments | 900×600 @100 | 4 |
| Legacy exact quote/suggestion/reply | 900×600 @100/125/150, 1920×1080 @100 | 16 |
| Legacy unavailable unsafe anchor | 900×600 @100 | 4 |
| Versioned exact checked local row | 900×600 @100 | 4 |
| Versioned dirty pending / Undo | 900×600 @100 | 4 |

All 308 captured core widget rectangles are registered and fully
visible: 296 enabled with reachable centers, 12 correctly disabled
in unsafe/pending states. All 108 observed rows have reachable centers
(92 fully visible, 16 clipped within list viewport). The four
versioned pending renders retain visible Undo, Reopen and Mark accepted
labels. Disabled action paint is observed, not a permission to activate.

The [manifest](VUX4-REVIEW-R0.manifest.json) records exact test/source
hashes, all 28 geometry and 16 format-flow observations, PNG/metadata
hashes, 32 private feedback-fixture hashes, eight identical legacy-backup
hashes and the exact synthetic common source/PDF files. Raw PNGs,
synthetic fixtures and logs stay in private ignored targets. Versioned
IDs can differ between runs, so compare matched case IDs and visual
regions, not raw bytes for dynamic names.

## Decision / limits

**Keep the existing Review layout.** Actual compact and wide controls
fit, and the initial list/detail clipping responds to the expected
scroll mechanism; no measured core defect warrants a speculative R1
redesign. Keep rounded, separated panes, local Review scope/status,
guarded decisions, the existing semantic palette and full accessible
labels. The generic Manage dialog host's actual Close label was
English even on VI setup (four focused observations), with unknown
widget geometry; report as a separate localization observation rather
than claiming sidebar clipping or changing the shared dialog behavior.

Reproduce from the recorded exact candidate with a fresh private
temporary base/output and no snapshot update:

```sh
umask 077
export TMPDIR="$(mktemp -d)"
export REQUIRE_SNAPSHOTS=1
unset UPDATE_SNAPSHOTS
cargo test --workspace vux4_review_r0_geometry_and_routes -- --nocapture --test-threads=1
cargo clippy --workspace --all-targets -- -D warnings
mkdir -p target
export VUX4_REVIEW_PICTURES="$(mktemp -d "$PWD/target/vux4-review-pictures-XXXXXX")"
cargo test --workspace vux4_review_r0_pictures -- --ignored --nocapture --test-threads=1
```

Historical before evidence is from the exact tested SHA above; later
integration gate/CI and independent final review remain separate.
Longer content, real populated libraries, native chooser/IME/AT and
actual window-manager/platform acceptance are not covered. New Review
semantics, persistence, portable formats, sharing or network are separate
scope, not implied by this baseline.
