# VUX-0a — baseline workspace tổng hợp

[English](VUX0A-BASELINE.en.md) · [Roadmap giao diện](OVERLEAF-UX-ROADMAP.vi.md) ·
[Manifest bằng chứng](VUX0A-BASELINE.manifest.json)

**24/12/2026, chỉ bằng chứng R0.** Main đã rà
`9eec75cc07e8f4903336b1c004720ad4d99fb47e` (PR60);
harness chỉ dành cho test đã chạy thật tại
`f89619b3e3982b56da1690a090e348cdd3d40cb2`. Manifest chứa hai tree,
hash source/lock/font/fixture và SHA-256 của PNG, không coi commit tài
liệu sau đó là SHA đã render. Đây là baseline mới để đối chiếu, chưa
triển khai style Overleaf, QA native hay nghiệm thu toàn VUX-0.

Các đề xuất palette xanh lá/neutral trước đây trong roadmap và chỉ mục trạng
thái được thay bằng hướng tím/lavender theo logo mới nhất của owner. Palette
chi tiết và style thuộc PR VUX-1 riêng; VUX-0a chưa triển khai.

## Bằng chứng đã có

| Phần | Kết quả thực |
|---|---|
| Hình học AccessKit compact | **24/24 ca** ở 900×600 và 1024×768 logic, EN/VI, sáng/tối, 100/125/150%; một Rust test thường, 4,04 s |
| Raster wgpu thật | **32/32 PNG**, không thiếu ca. 16 ở 900×600, 1024×768, 1366×768, 1920×1080 × EN/VI × sáng/tối @100%, thêm 16 ca compact @125/150%. Một Rust test ignore chạy chủ động, 9,95 s |
| Trạng thái thực | Code (LineEditor mặc định production)/split, cây file/outline/tab, nhận PDF một trang đánh dấu **Unverified**, cảnh báo bản địa hóa hiện rõ và có texture đọc trang hiện tại đã nhận; caption tích hợp tổng hợp |
| Bất biến | Tắt build trust, autosave, build-on-save; không build đang chạy, source không dirty, revision và byte source/config/PDF nguyên trạng; đúng viewport logic, scale/theme/locale thực; không nội dung riêng, mạng, cửa sổ native hay compiler |

Các control bản địa hóa bắt buộc, bật được, có vùng AccessKit hữu hạn
dương trong viewport: History, Layout, Minimize, Maximize, Close,
Code, Visual, More, Recompile, Compile options, tab `main.tex`.
Trạng thái PDF đã nhận có nhãn chính **Recompile** (Biên dịch lại), không
phải Compile (test riêng chưa có PDF đã kiểm Compile). Các cặp được chọn theo thứ tự caption, Code/Visual và Recompile/options
không chồng và thẳng hàng dọc; More không chồng hai mode. Mỗi raster chạy lại
các kiểm tra hình học tĩnh cụ thể đó. Chưa chứng minh không chồng mọi lệnh
khác, đường tương tác, mọi thao tác bàn phím/AT hay DPI thật.

Test không raster có 24 ca tham số, không phải 24 Rust test được phát hiện.
Test thứ hai ignore trong gate thường và được chạy chủ động; đúng binary
focus có engine 372, project 37 và UI **432 test được phát hiện** (UI
baseline 430 + một thường + một ignore). Hai test focus đều đạt 1/1,
431 test UI filtered. Báo cáo này chưa khẳng định full gate/CI; vẫn
cần gate bảo mật thường và review độc lập.

## Rà hình ảnh và giới hạn baseline

Đã xem cả 32 PNG qua tám contact sheet mỗi nhóm bốn ca và ảnh đại diện
đúng kích thước 900×600 EN sáng, 1024×768 VI tối @150% (1536×1152 vật lý)
và 1920×1080 EN sáng. Hai ngôn ngữ/theme đều hiện control toolbar và
caption bắt buộc, không thấy clipping rõ trong các trạng thái này.
Source compact wrap khá nhiều, nên phần độ rộng/mật độ VUX-2 có ích.
Lúc rộng có thêm nút toolbar; More vẫn còn. Nội thất Recompile và Code
active hiện xanh dương `#1B77D7`; track Visual inactive
`#CCCCCC` sáng / `#6B6B6B` tối ở mẫu này. Giấy PDF vẫn trắng ở dark mặc
định. Đây là pixel raster thực, không là palette mới hay chứng nhận
contrast. VUX-1 cần so các trạng thái tương đương với palette ngữ
nghĩa tím/lavender theo logo mới nhất của owner (hệ phân cấp theo tham chiếu
Overleaf, không lấy màu xanh Overleaf) và ratchet contrast không đổi. Bằng chứng
này không đổi palette.

Viền nhìn đen trong trình xem PNG không chứng minh viền cửa sổ native
đen: pixel thô 900×600 EN sáng (0,0), (4,4) và (450,4) có RGBA trong
suốt (0,0,0,0); (8,8) là frame đục (240,240,240,255). Vùng ngoài
clip/trong suốt của renderer và compositing của trình xem là giới hạn,
không phải test window manager. Giữ PNG thô không đổi. Gutter/resize/
kéo/snap/dirty close native, nhiều màn hình/IME và AT thật chưa kiểm.

Harness khởi tạo rõ và kiểm LineEditor Code mặc định production, không phải
TextEdit fallback tùy chọn. Kết quả trên đều từ lần chạy backend mặc định
mới; không tính bằng chứng fallback trước đó. Dùng bản copy riêng mới từ fixture tổng hợp đã track
`sample/hello/{main.tex,pho-typeset.toml,sections/method.tex}` và bộ sinh
PDF xác định có sẵn với marker ASCII `PHOTypesetSample`. Chờ trang đã
nhận và texture đọc ở scale hiện tại thật, có deadline giới hạn,
không chỉ page count hay sleep cố định. Chữ trên PDF chỉ là marker
fixture, không khẳng định đã compile source này. Kích thước giữ trong
khoảng renderer offscreen test hiện có: cỡ rộng 1×, HiDPI compact
tối đa vật lý 1536×1152.

## Chạy lại trên checkout riêng

Dùng dependency đã pin, target có build sẵn nếu có, không chạy GPU
snapshot đồng thời và **một** cargo job. Tạo output riêng mới trong
`target` bị ignore của checkout, tách state/log tạm. Không dùng dự án
thật, ảnh tham chiếu, desktop native hoặc `UPDATE_SNAPSHOTS`.

```sh
mkdir -p target
export TMPDIR="$(mktemp -d "$PWD/target/vux0a-tmp-XXXXXX")"
export VUX0A_PICTURES="$(mktemp -d "$PWD/target/vux0a-pictures-XXXXXX")"
chmod 700 "$TMPDIR" "$VUX0A_PICTURES"
mkdir -m 700 "$TMPDIR/runtime" "$TMPDIR/cache"
export XDG_RUNTIME_DIR="$TMPDIR/runtime" XDG_CACHE_HOME="$TMPDIR/cache"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true
export CARGO_BUILD_JOBS=1 REQUIRE_SNAPSHOTS=1
unset UPDATE_SNAPSHOTS DISPLAY WAYLAND_DISPLAY

cargo test --workspace --lib --locked --offline -j1 \
  vux0a_compact_workspace_accesskit_matrix -- --test-threads=1 --nocapture
# Thiết lập Linux local của lần đo (lavapipe đã cài):
export WGPU_BACKEND=vulkan LP_NUM_THREADS=2
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
export VK_ICD_FILENAMES="$VK_DRIVER_FILES"
cargo test --workspace --lib --locked --offline -j1 \
  vux0a_workspace_pictures -- --ignored --test-threads=1 --nocapture
sha256sum "$VUX0A_PICTURES"/*.png "$VUX0A_PICTURES/fixture-main.pdf"
```

Lần chạy ghi danh sách ca dự kiến trước, sau đó PNG + JSON từng ca
không ghi đè và PDF fixture tổng hợp thật. Manifest đã commit đối
chiếu đủ 32 tên/kích thước với PNG IHDR, dữ liệu ca, hash và 24 dòng
compact pass; danh sách thiếu rỗng. Ghi ICD Vulkan/lavapipe headless
đã cấu hình, bản Mesa cài, rustc/kernel, hash font nhúng, theme/locale,
hình học logic/vật lý và thời gian mỗi ca. Tổng thời gian từ fixture
tới PNG đã encode là 9,710 s (222–558 ms), **không** là tốc độ
paint/gõ/resize hay hiệu năng native. Driver/font/source khác có thể
cho hash khác; đây là artifact review, không phải ngưỡng golden snapshot
mới. Cả sáu golden snapshot đã commit cũ giữ nguyên. PNG thô, PDF
fixture, log và contact sheet nằm trong output private bị ignore;
chỉ metadata được commit.

## Còn mở

VUX-0b lấy trạng thái tương đương trước PR style liên quan: dashboard
đầy/rỗng/tag/search, Visual editor, editor-only/PDF-only/focus, menu và
palette, search có kết quả/rỗng, Review active/rỗng/guard, History
diff/guard restore, tab settings, compile/log/error/warning/Stop,
PDF freshness/zoom/export và preview AI opt-in. Không suy ra đã kiểm
từ một trạng thái Code/split. VUX-1 palette/button, VUX-2 chrome/mật
độ và các phase sau, M1a/M1b/M2 đường vào lệnh và nghiệm thu release
native là việc riêng. VUX-0a không thêm quyền, dependency, field
cài đặt, hành vi ghi source hay tính năng sản phẩm.
