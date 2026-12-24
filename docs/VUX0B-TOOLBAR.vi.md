# VUX-0b2a — bằng chứng toolbar editor đối chiếu trước VUX-2b

[English](VUX0B-TOOLBAR.en.md) · [Roadmap giao diện](OVERLEAF-UX-ROADMAP.vi.md) ·
[Trạng thái editor VUX-0b1](VUX0B-EDITOR.vi.md) · [Manifest bằng chứng](VUX0B-TOOLBAR.manifest.json)

**24/12/2026, chỉ R0 test/bằng chứng.** Main đã merge được kiểm:
`af024ab548d6fbae66223ec9f35d991828d7941d` (PR66, cải thiện nhỏ VUX-2a
với pane bo góc, gồm PR65 M1a-1). Harness test đúng ở head
`bfe1f07b7fa86594057403cef29f169a6c1ba448`, tree
`d565d530d8235dc13b0fb6ac803a53f2d4d2002e`. Commit ghi bằng chứng sau
không đổi tên SHA source đã chạy. Phạm vi là toolbar editor và popup
More/Heading đang có, không phải sáu menu gốc, triển khai thích ứng hay
nghiệm thu toàn bộ VUX-2b/VUX-2c/native. M1a-2 alias Dashboard sau đó
không nằm trong baseline ảnh này.

## Kết quả thực tế

| Phần | Phạm vi | Kết quả |
|---|---|---|
| Geometry AccessKit chọn lọc + hủy popup thật | LaTeX Code/split, Typst Code/split, LaTeX Visual/editor-only, mỗi trạng thái ở 900×600 và 1024×768 × EN/VI × sáng/tối × 100/125/150%; thêm LaTeX và Typst Code/split ở 1920×1080 × EN/VI × sáng/tối @100% | **80/80** ca, **160/160** mở popup và đóng bằng Esc thật |
| Format đang có + Undo rõ ràng | 900 và 1920 @100% EN sáng × LaTeX/Typst × Heading, Bold, Italic, Bullet list, Numbered list | **20/20** vòng đổi/Undo: 16 AT, 4 click con trỏ thật ở nút cuối |
| Raster wgpu thật | 6 trạng thái × EN/VI × sáng/tối @100%; thêm More LaTeX hẹp 900 × EN/VI × sáng/tối @125/150% | **32/32 PNG**, không thiếu ca; 13,02 s, test ignored chạy tường minh |
| Regression compact state VUX-0b1 cũ | 5 trạng thái đang có, cùng ma trận 24 compact | **120/120**, 48,26 s |
| Clippy workspace nghiêm ngặt | `--workspace --all-targets --locked --offline -j1 -- -D warnings` | **PASS**, 10,98 s |

Hai phần đầu nằm trong **một test Rust thường**, 36,26 s. Hai lượt raster
và regression trước mỗi lượt pass một test, không phải full gate.
Inventory phát hiện: engine **372**, project **37**, UI **453** (base
đã merge 451 + một test thường và một ignored); mỗi lượt focused lọc bỏ
452 test UI. Ca tham số không phải từng test Rust riêng. Full gate bảo
mật/CI/review và nghiệm thu native/WM/IME/AT vẫn riêng.

| Trạng thái ảnh đối chiếu | Baseline thật đã kiểm |
|---|---|
| 900 LaTeX Code/split More | H/B/I tràn vào More cùng nhau, sáu hàng heading, hàng đậm/nghiêng và dải icon nâng cao; icon Settings vắng ở width pane này, các đường Settings có sẵn khác không đổi. |
| 1920 LaTeX Code/split Heading | H, B, I trực tiếp; H mở sáu hàng menu thật Normal đến Subparagraph, không có mục nâng cao trong popup đó. |
| 1920 LaTeX Code/split More | Các lệnh nâng cao vẫn trong một hàng chín icon ở More dù editor còn rộng; H/B/I trực tiếp. |
| 900 Typst Code/split More | Sáu hàng heading và B/I ở More; không có Symbol, Citation disabled trong dải nâng cao; giữ các icon khác. |
| 1920 Typst Code/split More | Cùng gate Typst, H/B/I trực tiếp; dải tám icon. |
| 900 LaTeX Visual/editor-only More | Visual ngữ nghĩa hiện tại, switch Code/Visual thật; pane rộng hơn nên H/B/I và icon Settings trực tiếp, cùng lệnh nâng cao. Giữ heading, đoạn đậm, danh sách, bảng và khối raw opaque đang có, không thêm hành vi Visual. |

Đo theo toolbar thật được hiển thị, không suy diễn chỉ từ width cửa sổ.
Các control được chọn có rectangle AccessKit logic hữu hạn/dương, đúng
role/enablement và thứ tự/không chồng lấn đã kiểm. Focus bàn phím thật +
Enter và AccessKit Click thật mở More/Heading đang có; hover con trỏ ở
đuôi và Esc đóng popup, source/revision không đổi. **0/160** lần hủy
focused và **0/32** lần hủy raster trả focus về nút mở ở frame đo. Ghi
đây là giới hạn focus bàn phím baseline, không phải đã khôi phục focus
đạt hoặc tuyên bố AT native.

Bốn ca Numbered list click đúng nút nâng cao cuối More bằng PointerMoved,
frame nhấn và nhả primary riêng, không dùng AT click. Trước khi nhả,
buffer active/inactive và toàn bộ file fixture không đổi. Nhả tạo đúng
text LaTeX `enumerate` hoặc Typst `+ Method` chưa lưu, tăng đúng một
revision; một Undo toolbar thật phục hồi text gốc và tăng đúng một
revision nữa. 16 ca AT cũng kiểm text H/B/I/Bullet mong đợi và một Undo,
không khẳng định +1 chính xác cho 16 ca đó. File mở thứ hai, source/config/
PDF trên đĩa và build/trust không đổi; giữ dirty semantics hiện tại sau
Undo. Không chứng minh mọi hành động icon, shortcut native hay mọi đường
clip/bàn phím. Click con trỏ đuôi thật mạnh hơn việc coi mọi rectangle AT
dương đều hit-test đầy đủ.

## Quan sát baseline và đối chiếu tiếp theo

Đã xem ảnh đại diện full-size ở hai theme, EN/VI, Code/Visual, hẹp/rộng.
Trong More hẹp 900 EN sáng và Heading trực tiếp rộng 1920 sáng, hàng
Normal thật rộng **586 điểm logic** (khoảng 600 gồm padding popup). More
hẹp tràn qua panel Files, editor và một phần PDF; dropdown H chỉ sáu
hàng ngắn cũng quá rộng. More rộng vẫn là dải icon nhỏ dù toolbar còn
nhiều chỗ để hiện trực tiếp. Đây là mục tiêu mật độ trước thích ứng,
không phải tuyên bố đuôi bị clip/hỏng handler: click đuôi và hủy đã
thành công. Không xem assertion H/B/I đi cùng nhau hoặc dải ngang đơn
là yêu cầu style cố định khi VUX-2b chủ động đổi nhóm. Test trước/sau
mới phải giữ bao phủ chính xác lệnh trực tiếp/bù trong More, gate Typst
và Visual an toàn, group-fit đo độc lập, interaction bounds thích hợp,
đuôi wrap/cuộn tới được, đúng edit/Undo và bất biến source khi hủy.
Không đổi semantics lệnh, quyền hay thêm mode editor thứ ba.

Giữ palette tím/lavender theo logo đã merge, gap pane 4 điểm và pane
bo góc tách biệt. PDF fixture một trang được adopt, không biên dịch từ
source; đã kiểm freshness Unverified và reading texture thật ở split
hiển thị. Dù thumbnail tối rộng ban đầu nhìn như nền trắng, vùng marker
**PNG raw** `[1150,160,1800,500)` @100% có SHA-256 RGBA decoded giống hệt
`42416a477f0ea6d682e41589c2b2faa3da71b0403147420a80c26f81c68a745f`
trên cả 12 ảnh split rộng, 1589 pixel tối opaque mỗi ảnh. Như vậy không
thiếu marker trong raw này so với crop sáng thấy marker; không phải proof
nội dung/anchor PDF đầy đủ hay QA native. Quan sát PDF-only 400% của
VUX-0b1 cũ với marker ngoài vùng nhìn là trạng thái khác, vẫn được giữ.
Popup More hẹp có thể che một phần marker mà PDF không hỏng. Vùng trong
suốt ngoài headless vẫn có: mẫu More hẹp 900 EN sáng các điểm `(0,0)`,
`(4,4)`, `(450,4)` là RGBA `(0,0,0,0)`, `(8,8)` là frame opaque
`(242,241,246,255)`. Nền đen viewer không phải gutter resize/compositor
native.

## Tái lập bằng output synthetic riêng tư

Dùng checkout cô lập, GPU serial độc quyền và Cargo offline một job.
Không dùng tài liệu thật, build trust, clipboard hệ điều hành/chụp native
hay `UPDATE_SNAPSHOTS`. Golden có sẵn giữ nguyên; chỉ tạo thư mục riêng tư
mới, ignored trực tiếp dưới `target` của checkout.

```sh
mkdir -p target
umask 077
RUN="$(mktemp -d "$PWD/target/vux0b2-toolbar-run-XXXXXX")"
export TMPDIR="$RUN/tmp"
export XDG_CACHE_HOME="$RUN/cache" XDG_RUNTIME_DIR="$RUN/runtime"
export XDG_CONFIG_HOME="$RUN/config" XDG_DATA_HOME="$RUN/data" XDG_STATE_HOME="$RUN/state"
mkdir -p "$TMPDIR" "$XDG_CACHE_HOME" "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_STATE_HOME"
export VUX0B2_TOOLBAR_PICTURES="$(mktemp -d "$PWD/target/vux0b2-toolbar-pictures-XXXXXX")"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true
export CARGO_BUILD_JOBS=1 REQUIRE_SNAPSHOTS=1
unset UPDATE_SNAPSHOTS DISPLAY WAYLAND_DISPLAY
cargo test --workspace --lib --locked --offline -j1 \
  vux0b2_toolbar_geometry_and_cancel -- --test-threads=1 --nocapture
export WGPU_BACKEND=vulkan LP_NUM_THREADS=2
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
export VK_ICD_FILENAMES="$VK_DRIVER_FILES"
cargo test --workspace --lib --locked --offline -j1 \
  vux0b2_toolbar_pictures -- --ignored --test-threads=1 --nocapture
cargo test --workspace --lib --locked --offline -j1 \
  vux0b_editor_compact_state_matrix -- --test-threads=1 --nocapture
cargo clippy --workspace --all-targets --locked --offline -j1 -- -D warnings
sha256sum "$VUX0B2_TOOLBAR_PICTURES"/*.png "$VUX0B2_TOOLBAR_PICTURES"/fixture-*
```

[Manifest](VUX0B-TOOLBAR.manifest.json) đối chiếu đủ 80 dòng geometry,
20 interaction, 120 ca regression trước, metadata PNG plan/thật, kích
thước/hash, vùng marker raw rộng, hash source/lock/font/fixture và profile
renderer. Ghi đúng source head trước commit docs bằng chứng. PNG/PDF
raw, biến thể source/log là file ignored riêng tư, không commit ảnh.
Tổng thời gian setup đến PNG encode từng ca là 12,723 s (241–840 ms),
không phải latency gõ/native hay benchmark hồi quy. Không update golden.
Baseline sáu menu gốc VUX-0b2b và PDF/log/zoom/worker VUX-0b3 là R0 riêng,
sau đó cải thiện mật độ R1 đúng scope và review/CI độc lập.
