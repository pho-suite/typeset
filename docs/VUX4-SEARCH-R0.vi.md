# VUX-4 Search — Baseline R0 synthetic

[English](VUX4-SEARCH-R0.en.md) · [Manifest bằng chứng](VUX4-SEARCH-R0.manifest.json) · [Roadmap visual](OVERLEAF-UX-ROADMAP.vi.md) · [Trạng thái](ROADMAP-STATUS.vi.md)

**25/12/2026 — có bằng chứng chạy focused và raster thật; gate tích hợp/CI chưa chạy.** Chỉ test/bằng chứng. Main đối chiếu `bc7ec55fd465d6fea681c3c4f3425e0be4f24b99` (PR81); harness đã chạy chính xác `122303d58210b67668268728b11373a5112b42fa`, tree `a2c3d7b480f9780ff81addf2ff44ada225719c66`. Không đổi runtime, ghi source, dependency hoặc golden.

Workspace đầy đủ thật dùng LineEditor mặc định production, Search thật, PDF text sinh riêng và dự án synthetic riêng. Buffer main dirty chứa `đ K k kk`; file khác chứa `k`; file thứ ba có 64 hit preview dài giới hạn. Strict shell ban đầu từ chối 🦀 U+1F980 (thiếu glyph monospace); **chỉ** fixture mới thay tiền tố bằng `đ` đa byte một ký tự được hỗ trợ, giữ offset và hành vi Kelvin/hoa thường/nguyên từ. Test Unicode 🦀 UI và engine cũ không đổi và đều pass. Không override font/fallback, dự án thật hoặc provider. Token pane cấu hình vẫn radius 6 pt, gap 4 pt; ảnh cho thấy palette tím và pane bo góc tách biệt như hiện tại.

## Kết quả thực tế

| Kiểm tra | Quan sát |
|---|---|
| Geometry có kết quả | **28/28**: 900×600/1024×768, EN/VI, sáng/tối, 100/125/150%, cộng 1920×1080 @100%. 336 node AT duy nhất có geometry widget; 168/168 control hành động và 84/84 dòng kết quả có hit bounds đầy đủ; geometry 84 label status/header thụ động. Đo chữ thật vẽ/clip query, options, button và dòng. |
| Input/điều hướng thật | **8/8** ca quan sát hoàn tất compact/wide @100% EN/VI × sáng/tối. Hover native và Craft thật, 190 record pointer/380 frame press-release trong focused test. 8/8 ca focus egui dòng thật, mũi tên/Enter/Space/Option-Space không chèn source; count nhóm thật 3→5→4, đổi tiêu chí mất report cũ, no-result, Hide/mở lại giữ query, wheel đến đuôi và click primary native thật. **Focus pointer còn lỗi như dưới**, không coi đạt. |
| Disabled | **2/2** không project compact EN/VI @125%: query, hai options và Search disabled thật; bốn ảnh không project thể hiện các control. |
| Render/kiểm tra | 32/32 ảnh WGPU/Vulkan lavapipe thật, 43,51 giây. Hai Rust test mới qua, 0 lỗi, 1 raster ignored tường minh (focused thường 73,40 giây). Engine Search cũ 3/3, UI Search 1/1 qua. Clippy strict all-target workspace qua (10,52 giây); inventory UI 485 test. |

Cả 28 ca mở query và 8 ca mở lại đều có focus Craft và AT thật. Phần text Craft sở hữu pointer hover; hover egui root riêng là false, nên kiểm tra hai cơ chế sensing thật và query đã gõ. Bốn phép đo text status VI @125% có glyph không elide nhô dưới 1 pt logic khỏi rect label nhưng nằm trọn clip thật; không suy là cắt chữ. Record riêng node AT vắng/trùng, chỉ AT, widget/hit và chữ thật vẽ khớp; thiếu widget hoặc label rút gọn không được coi là nhìn thấy đầy đủ.

### Phát hiện đo được (R0 chưa sửa)

- **Lệch focus/cursor khi chọn kết quả bằng chuột:** cả **8/8 click cùng file + 8/8 click đuôi khác file** primary thật mở file đúng và đặt caret lưu TextEditState chính xác (4 và 6489). Nhưng live egui focus là **None**, cursor app còn 2 của đích bàn phím trước trong khi caret lưu đúng. Điều kiện âm compact EN/sáng giữ tường minh trong baseline. Chọn bằng bàn phím và guard source/disk đều qua. R1 hẹp phải đồng bộ focus/cursor qua route Search cũ; không đổi thuật toán Search hay ghi dữ liệu.
- **Cảnh báo sai external-change khi dirty, mục riêng:** toast lỗi thật báo source thay đổi trên disk dù tập file và byte fixture không đổi. Main chỉ dirty trong bộ nhớ. `file.external_status` đối chiếu disk với `document.text` dirty hiện tại thay vì snapshot original (`crates/engine/src/lib.rs:3028–3049`), poll UI phát cảnh báo (`crates/ui-egui/src/editor.rs:377–407`). Toast che tâm pointer thật của dòng cuối (layer Middle) ở **8/8** ca tương tác; mỗi lần chờ hết hạn tự nhiên rồi lấy lại hit thật của đuôi, không xóa state test. Rà ngữ nghĩa R2 riêng, không thuộc R1 focus Search hẹp. Không sửa engine/storage ở R0.
- **Preview dài:** wheel/End thật đến đuôi, không gán kết quả giả. Ở mỗi ảnh Vulkan compact đuôi dài (4 ảnh), giữ 64 dòng AT, 9 dòng geometry nhìn trọn, 10 galley chữ vẽ thật và elide; dòng cuối có focus, bounds đầy đủ, preview rút gọn. Không suy preview vẽ đủ từ tên AT đầy đủ. Fixture nhỏ không lấy mẫu được trạng thái Cancel pending thật sau input: không gọi Cancel, gán running giả hoặc khẳng định test hủy.

## Raster và tái hiện

Đã xem cả 32 ảnh thật (20 ca compact đủ trạng thái, 4 wide có kết quả, 8 compact có kết quả ở scale cao) qua contact sheet riêng và ảnh full-size mẫu. 24 ảnh dirty idle/no-result/có kết quả thấy toast cảnh báo sai thật ở đáy; 4 ảnh đuôi dài cho thấy toast hết tự nhiên và dòng cuối có focus, 4 ảnh không project cho thấy control disabled. Đây là quan sát, không phải mock đã dọn đẹp hoặc duyệt thiết kế. Không đổi pane/brand.

[Manifest](VUX4-SEARCH-R0.manifest.json) lưu hash fixture riêng, ảnh, metadata/plan, log, record focused control/paint và route, tóm tắt từng ảnh và đuôi dài, hash log chẩn đoán trước. Text toast nhúng chỉ thay tiền tố path synthetic ngẫu nhiên riêng; hash thô chứng minh file gốc. Ảnh/log synthetic thô giữ riêng trong target ignored.

Tái hiện trên harness ghi nhận hoặc bản tích hợp không đổi, với `TMPDIR` riêng mới, strict snapshot, không UPDATE:

```sh
cargo test --workspace --lib --locked --offline -j1 vux4_search_r0 -- --test-threads=1 --nocapture
cargo test --workspace --lib --locked --offline -j1 project_search -- --test-threads=1 --nocapture
cargo clippy --workspace --all-targets --locked --offline -j1 -- -D warnings
# Thư mục mới mode 0700 trực tiếp trong target/vux4-search-* ignored của worktree:
mkdir -p target
export VUX4_SEARCH_PICTURES="$(mktemp -d "$PWD/target/vux4-search-XXXXXX")"
chmod 700 "$VUX4_SEARCH_PICTURES"
unset UPDATE_SNAPSHOTS
REQUIRE_SNAPSHOTS=1 cargo test --workspace --lib --locked --offline -j1 vux4_search_r0_pictures -- --ignored --test-threads=1 --nocapture
```

Baseline không khẳng định nghiệm thu WM/IME/AT native, compile/save, sửa source thật, gate tích hợp/CI, regex/replace hoặc duyệt R2 rộng hơn. R1 focus đo được và rà cảnh báo dirty riêng vẫn tách biệt.
