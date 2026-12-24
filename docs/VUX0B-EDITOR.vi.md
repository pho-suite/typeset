# VUX-0b1 — bằng chứng trạng thái editor trước VUX-2a

[English](VUX0B-EDITOR.en.md) · [Roadmap giao diện](OVERLEAF-UX-ROADMAP.vi.md) ·
[Baseline VUX-0a](VUX0A-BASELINE.vi.md) · [Manifest bằng chứng](VUX0B-EDITOR.manifest.json)

**24/12/2026, chỉ test/bằng chứng R0.** Main đã rà
`2e5142754e5f6fe836318938612001140864e9f0` (PR63, style tím/lavender
theo logo đã merge). Harness chỉ dành cho test chạy thật tại
`fb06a019340c1bccc095f24553b38ce6d25c3bb2`; tài liệu sau không đổi
SHA đã test. Đây là phần trạng thái editor của VUX-0b trước VUX-2a,
chưa triển khai density, baseline mọi menu hay nghiệm thu QA native.

## Kết quả thực

| Phần | Phạm vi | Kết quả |
|---|---|---|
| AccessKit compact | Năm trạng thái × 900×600/1024×768 logic × EN/VI × sáng/tối × 100/125/150% | **120/120**, một Rust test thường, 49,97 s |
| Raster wgpu thật | Năm trạng thái × 900×600/1920×1080 logic × EN/VI × sáng/tối @100%, thêm Visual @900×600 và 125/150% × EN/VI × sáng/tối | **48/48 PNG**, một Rust test ignore chạy chủ động, 29,78 s, không thiếu ca |

Hai lần focus đều đạt 1/1 (444 test UI filtered). Đúng inventory phát
hiện: engine 372, project 37, UI **445** (443 đã merge trước + một test
thường và một ignore). Ca tham số không phải Rust test độc lập.
Gate bảo mật đầy đủ/CI và review độc lập vẫn riêng; đây không phải
QA input/window manager/AT native hay release.

| Trạng thái trong manifest | Thao tác thật đã kiểm | Baseline quan sát |
|---|---|---|
| Tabs mở rộng, Code/split | Đóng/mở disclosure cây file và outline thật; mở draft và file tên dài riêng qua cây file; chủ động chèn draft chưa lưu bằng API engine có sẵn, UI xác nhận đóng tab thật rồi Cancel; cuộn ngang thật nếu cần để tới tab dài và chọn bằng AccessKit | Tab dài active và vùng đóng hiện đủ; strip compact cuộn và cắt nhãn tab trước (chấm dirty vẫn hiện ở mẫu 900×600), cả ba tab vừa ở 1920. Dòng file tên dài rút gọn bằng hình ảnh. Không đòi tất cả tab cùng vừa. |
| Files thu gọn, Code/split | Hide panel thật, mở lại qua rail File tree, thu gọn lần nữa; disclosure gốc đã kiểm roundtrip riêng | Rail còn, control file/outline vắng; Code tăng độ rộng, PDF giữ. Source compact wrap ít hơn. |
| Visual, editor-only | Bấm heading outline hiện có, Layout → Editor only, Visual → Code → Visual qua radio thật; source và revision không đổi | Cả 16 ảnh Visual hiện preamble gập, heading và prose in đậm được render, bullet, bảng hai cột đơn giản, sau đó môi trường `twocolentry` chưa hỗ trợ ở dạng source thô. Đây là mode soạn ngữ nghĩa, không phải layout PDF khớp trang, tính năng chỉnh bảng mới hay chứng minh parser tổng quát. |
| PDF-only | Layout → PDF only thật; không có control editor; kiểm texture đọc trang PDF đã nhận hiện tại | Rail/cây file còn, cảnh báo Unverified hiện, Recompile/options tách riêng. 900 rộng hiện marker fixture ở khoảng 170%; 1920 rộng hiện 400% và vùng trắng của trang với marker ngoài vùng nhìn sau chuyển fit/anchor/zoom hiện có. Texture đã nhận được kiểm; không khẳng định lỗi render trắng hay chứng minh nội dung/anchor đúng. Giữ baseline này, có thể thêm bằng chứng Fit Page tương đương riêng trước VUX-2c. |
| Focus Code | Layout → Focus mode thật, Escape thoát, vào lại; khi thoát giữ preference pane và độ rộng cũ | Caption trên và toolbar editor còn; rail, status bar, control PDF ẩn. Field `file_panel` trong manifest là preference `show_left` giữ lại, không phải độ hiện thực khi Focus ẩn rail. |

Mọi ảnh dùng Code LineEditor mặc định production (có kiểm); Visual dùng
editor ngữ nghĩa sẵn có. Mọi ca nhận PDF tổng hợp xác định một trang thật
khi đầu tiên và chờ texture đọc hiện tại. Trạng thái hiện PDF kiểm texture
cuối và cảnh báo Unverified bản địa hóa; khi PDF ẩn vẫn giữ file/generation
đã nhận mà không khẳng định raster đọc hiện ra. Marker PDF không do compile
source. Không gọi compiler, build trust, mạng, autosave hay build-on-save.
Chèn dirty chỉ nhằm tạo fixture test; text buffer, cờ dirty, revision và
byte trên đĩa source/config/PDF nguyên trạng sau setup và thao tác UI hủy.

## Hình học và rà ảnh

Control được chọn có bound AccessKit bật, hữu hạn, dương trong viewport
logic; các cặp caption, Code/Visual và Recompile/options theo thứ tự/thẳng
hàng, More không chồng hai mode. Bound nút đóng tab active nằm trong tab;
tab dài tới được sau cuộn thật trước khi chọn. Kiểm thêm rail, file/outline,
editor và PDF có/vắng đúng theo trạng thái. Ở 1920 kiểm bound/thứ tự ba
tab; compact không giả vờ tab ngoài màn hình cùng vừa. Đây là bound tĩnh
chọn lọc và thao tác thật nêu trên, chưa kiểm mọi hit/chồng lấn control
hay mọi đường bàn phím.

Đã xem cả 48 PNG qua 12 contact sheet và ảnh đại diện đúng kích thước
tabs mở rộng 900 EN sáng, Visual editor-only 900 VI tối @150%, PDF-only
1920 EN sáng, Focus 900 VI tối. Control tím và lớp neutral/violet hiện
đúng style đã merge, không thấy clipping rõ ở control trọng yếu đã chọn.
Strip tab compact cuộn, nhãn dài và khoảng trống lớn của toolbar rộng
là mục tiêu so trước/sau có ích cho VUX-2a/2b, không là khẳng định đúng
mọi hành vi. Vùng ngoài PNG headless vẫn trong suốt: mẫu tabs 900 EN sáng
tại (0,0), (4,4), (450,4) RGBA (0,0,0,0); (8,8) frame đục
(242,241,246,255). Nền đen của trình xem không phải gutter/resize native.

## Tái lập bằng chứng riêng

Dùng harness/profile checkout riêng như VUX-0a, một slot GPU tuần tự
độc quyền và một cargo job offline. Tạo output riêng mới trong `target`
bị ignore của checkout; không cập nhật golden, dùng dự án thật, chụp
desktop native hay gửi dữ liệu.

```sh
mkdir -p target
export TMPDIR="$(mktemp -d "$PWD/target/vux0b-editor-test-XXXXXX")"
export VUX0B_EDITOR_PICTURES="$(mktemp -d "$PWD/target/vux0b-editor-pictures-XXXXXX")"
chmod 700 "$TMPDIR" "$VUX0B_EDITOR_PICTURES"
mkdir -m 700 "$TMPDIR/runtime" "$TMPDIR/cache"
export XDG_RUNTIME_DIR="$TMPDIR/runtime" XDG_CACHE_HOME="$TMPDIR/cache"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true
export CARGO_BUILD_JOBS=1 REQUIRE_SNAPSHOTS=1
unset UPDATE_SNAPSHOTS DISPLAY WAYLAND_DISPLAY

cargo test --workspace --lib --locked --offline -j1 \
  vux0b_editor_compact_state_matrix -- --test-threads=1 --nocapture
export WGPU_BACKEND=vulkan LP_NUM_THREADS=2
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
export VK_ICD_FILENAMES="$VK_DRIVER_FILES"
cargo test --workspace --lib --locked --offline -j1 \
  vux0b_editor_state_pictures -- --ignored --test-threads=1 --nocapture
sha256sum "$VUX0B_EDITOR_PICTURES"/*.png
sha256sum "$VUX0B_EDITOR_PICTURES"/fixture-*
```

Output không ghi đè ghi dự kiến ca, biến thể fixture thật chính xác
(sample tổng hợp đã track, PDF sinh, source Visual, hai file source thêm
và byte chèn dirty), hình học/trạng thái/tên file dirty và thời gian từng
ca, PNG thô và hash thật. [Manifest](VUX0B-EDITOR.manifest.json) commit đối
chiếu 120 dòng pass và 48 header/kích thước/hash PNG, không thiếu ca, ghi
hash source/lock/font/fixture và profile lavapipe/Mesa đã cấu hình.
Tổng thời gian từ fixture tới PNG đã encode từng ca 29,366 s (262–995 ms)
không là hiệu năng gõ/resize hay latency native. Không thêm so golden/ngưỡng
mới; ảnh golden VUX-0a/VUX-1 giữ nguyên. PNG/source/PDF/log/contact sheet
thô riêng trong output ignore.

## Còn lại

VUX-0b2 bằng chứng editor/menu/overflow và trạng thái toolbar trước VUX-2b,
VUX-0b3 bằng chứng toolbar PDF/log/zoom/guard trước VUX-2c; dashboard, search/
Review/History, settings, preview AI và QA release native là phần riêng.
R1 density phải giữ gap pane 4 điểm, preference layout, caption/guard đóng
dirty native và ý nghĩa hai mode; không thêm persistence, tính năng/quyền.
Đường alias-only M1a là PR riêng. Lặp lại trạng thái tương đương trước/sau
VUX-2a kể cả regression ranh giới rộng/compact cụ thể; không hạ kiểm tra
để hợp thức hóa đổi style.
