# VUX-0b3 — baseline toolbar và preview PDF có kiểm

[English](VUX0B3-PDF-TOOLBAR.en.md) · [Roadmap visual](OVERLEAF-UX-ROADMAP.vi.md) ·
[Bằng chứng editor VUX-0b1](VUX0B-EDITOR.vi.md) · [Manifest bằng chứng](VUX0B3-PDF-TOOLBAR.manifest.json)

**24/12/2026, R0 chỉ test/bằng chứng; focused/raster thực tế đã kiểm, full gate/merge/QA native còn chờ.**
Base main `d2bfd1ca9da294eda1f84d27c16d8d7f98b88cd8` (PR67), source test đúng
`348390143516204017d0fd736659dd31b9671a19` (patch giữ nguyên từ
`cd347d21bde1c37b63d0dfdbc7dc9d7da8e5c845`). Base gồm hướng pane bo góc/tách
biệt owner chốt (PR66), palette cũ và alias M1a. Baseline không triển khai
VUX-2c hay thao tác PDF mới.

## Kết quả thực tế

| Kiểm | Phạm vi | Kết quả |
|---|---|---|
| Geometry và control thật | Split logic 900×600 / 1024×768, EN/VI sáng/tối ở 100/125/150%; PDF-only rộng 1920×1080 ở 100%, hai ngôn ngữ/theme | **28/28** ca tham số, 1/1 test Rust, 42,71 s |
| Chụp PNG thật | Bảy trạng thái × bốn tổ hợp ngôn ngữ/theme; zoom popup compact đã chọn thêm 125/150% | **36/36** PNG, 1/1 test Rust ignored chạy tường minh, 16,43 s |
| Clippy workspace nghiêm | all targets, `--locked --offline -j1 -- -D warnings` | Pass |

Inventory engine 372, project 37, UI 455; ca tham số trên không phải số
test Rust riêng. Không đổi source runtime/golden/UI. Cả sáu golden PNG
byte-identical với PR67. Không `UPDATE_SNAPSHOTS`, compiler, picker native,
clipboard ngoài app, mạng, lưu annotation, build trust hoặc project thật.

## Bảy trạng thái raster thực và nội dung kiểm

| Trạng thái | Bằng chứng app thật | Quan sát hành vi hiện có |
|---|---|---|
| Không PDF / Split (4) | Không file, Unknown, 0 trang, không texture/key đã nhận, Export disabled; popup zoom thật có zoom/fit disabled, không preset 400% | Empty state bản dịch rõ. Invert có hiện/enabled, không kích. Compile/options còn hiện, không build. |
| Compact đã chọn / popup zoom (12) | Chọn marker thật từ TextRun AccessKit; Copy/Annotate trong popup lúc pane hẹp; test focused kích Copy thu output local | 93% sau Fit Page tường minh, Unverified; menu che nhiều editor/PDF, tail 400% ban đầu clip/offscreen. Wheel thật hiện tail rồi pointer click đặt 4.0, không kích AT trên node bị clip. |
| PDF-only rộng đã chọn / Fit Page (4) | Đổi Layout thật, Fit Page, marker chọn hiện trên texture đã nhận; Copy/Annotate trực tiếp | Nhãn 300%, 1/1, marker hiện và selection xanh; file source vẫn active sau layout, notice Unverified. Previous/Next/Page disabled với một trang. |
| Đang tải PDF trước / Split (4) | Preset 100% tường minh; giữ generation cũ, thay PDF fixture local khác độ dài, pause checked candidate thật | Texture trước thật với Reading PDF…, Cancel và notice preview trước; Outdated, không current key, Export/Annotate disabled. Focused test chọn/copy chữ cũ đang đọc được, không phải quyền export artifact hiện tại. |
| Hủy tải, preview trước / Retry (4) | Cancel thật giữ generation/texture trước, hết pending; target Retry | Outdated/không current key, notice hủy và preview trước. **Export nhìn enabled** ở các ảnh hủy, nhưng focused click có guard từ chối chooser khi thiếu checked key. Retry chạy tiếp worker kiểm, nhận fingerprint/generation mới, từ chối event chọn page cũ. |
| Compile log / Split (4) | Focus control log thật, Enter mở, Back to PDF khôi phục texture đã nhận | No problems/No diagnostics, không phải compile thành công/output fresh. Export ẩn trong toolbar log. |
| PDF-only rộng / popup zoom (4) | Fit Page tường minh, marker đọc được thật và popup zoom rộng | 300%, Unverified; Annotate trực tiếp và control page/zoom, không trùng row Copy/Annotate compact. Preset dưới viewport scroll giữ AT bounds danh nghĩa, ghi riêng hit-testability. |

Focused cases mở source thứ hai thật, chọn text AccessKit và
`OutputCommand::CopyText` local (so marker bỏ khoảng trắng do tách glyph),
Annotate mode on/off trực tiếp/overflow không lưu annotation, vào popup
bàn phím/Escape, wheel/pointer preset 400% thật, Fit Page, log/Back, giữ
old generation khi pending, Cancel/Retry và từ chối ID page cũ. Copy
compact ở overflow zoom **24/24**, Copy rộng trực tiếp **4/4**. 28 ca giữ
nguyên buffer set, text, dirty/revision, active path và bytes source/config.
Chỉ cố ý đổi PDF fixture tổng hợp ngắn hơn hai byte; test kiểm đúng PDF
bytes dự kiến, fingerprint cũ/mới và không file annotation, chooser hay ghi
source. Một trang thôi: không claim kiểm multi-page navigation, typed zoom,
invert, thumbnail hay build/Stop thật.

## Quan sát mật độ và focus cho VUX-2c sau

Đã xem 36 ảnh thật qua chín contact sheet tổng hợp. Pane bo góc cũ, palette,
Code source và guard text còn giữ; không thấy mất control đang hiện ở trạng
thái đã kiểm. Trong cả 16 ảnh popup zoom, chiều rộng row MenuItem enabled
đủ hit-test **và chiều rộng interaction thật** 586,0pt logic ở 100%/150%,
585,625pt ở 125% (~65% viewport compact 900pt). Rộng dư so với nhãn ngắn,
che nhiều nội dung. Node AT danh nghĩa ngoài vùng clip không tự coi là
clickable; focused test đòi clip interaction đủ và wheel thật trước khi
nhắm tail.

**Escape đóng popup nhưng focus không trở lại trigger:** 0/28 focused và
0/16 popup ảnh. Đây và chiều rộng đo được là ứng viên cải thiện nhỏ VUX-2c:
popup hẹp vừa chữ, vẫn bounded/scroll/bàn phím/AT và focus trở lại; giữ
mọi option/guard cũ. Export nhìn enabled sau cancel là mismatch trình bày
riêng, không có quyền export bytes stale. R0 không đổi runtime, disabled
semantics, tolerance hay route feature.

Fit Page rộng ở fixture một trang cho marker khoảng 300%; quan sát riêng
[VUX-0b1 PDF-only rộng 400%](VUX0B-EDITOR.vi.md) marker ngoài viewport vẫn
còn, baseline này không sửa. Texture an toàn đã nhận/Unverified không phải
kết quả build hay chứng minh fit/render native đúng.

## Tái lập và ranh giới bằng chứng

Dùng harness LineEditor mặc định production VUX-0a/0b1 và output riêng mới
ignored trong checkout. Test controls thường không cần GPU; raster chỉ
chạy tường minh. Khi so sau này dùng cùng fixture tổng hợp và profile
renderer; không project thật hay ảnh desktop.

```sh
mkdir -p target
umask 077
export TMPDIR="$(mktemp -d "$PWD/target/vux0b3-pdf-test-XXXXXX")"
export VUX0B3_PDF_PICTURES="$(mktemp -d "$PWD/target/vux0b3-pdf-pictures-XXXXXX")"
mkdir -m 700 "$TMPDIR/runtime" "$TMPDIR/cache"
export XDG_RUNTIME_DIR="$TMPDIR/runtime" XDG_CACHE_HOME="$TMPDIR/cache"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true
export CARGO_BUILD_JOBS=1 REQUIRE_SNAPSHOTS=1
unset UPDATE_SNAPSHOTS DISPLAY WAYLAND_DISPLAY
cargo test --workspace --lib --locked --offline -j1   vux0b3_pdf_toolbar_geometry_and_controls -- --test-threads=1 --nocapture
export WGPU_BACKEND=vulkan LP_NUM_THREADS=2
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
export VK_ICD_FILENAMES="$VK_DRIVER_FILES"
cargo test --workspace --lib --locked --offline -j1   vux0b3_pdf_toolbar_pictures -- --ignored --test-threads=1 --nocapture
```

Fixture cũ `PHOTypesetSample` 1455 byte khớp PDF tổng hợp PR64; mới
`NewPreviewText` 1453 byte có fingerprint/độ dài khác. Hash hai file,
source/config fixture tracked, hash source/harness đúng, plan, 36 hash/kích
thước PNG, trạng thái worker/disabled/geometry từng ca, AT bounds và
interaction bounds thật của popup, hash log nằm trong manifest. Ảnh thô/
selection/contact sheet/project tạm giữ ignored và riêng. `elapsed_ms` đo
fixture tới PNG và bước guard sau chụp quy định (tổng 16,086 s, min 96/max
560ms), không phải performance hay nghiệm thu WM/DPI/IME/AT native. QA native,
PDF nhiều trang/typed zoom/thumbnail/build/Stop thật và VUX-2c sau còn mở.
