# VUX-1 — palette logo, control và bằng chứng tổng hợp đối chiếu

[English](VUX1-STYLE-EVIDENCE.en.md) · [Roadmap visual](OVERLEAF-UX-ROADMAP.vi.md) ·
[Manifest bằng chứng](VUX1-STYLE-EVIDENCE.manifest.json) · [Baseline trước VUX-0a](VUX0A-BASELINE.vi.md)

**24/12/2026, R1 chỉ style, candidate local đã kiểm đang chờ merge.**
Main base `de12f7ddf546d5fbcc088316e034dcddd083598d` (PR62).
Source được chạy test đúng `d48da77d8a39da03cdc78f12a8e67aa210e07270`
(tree `5efbec3d5ff78142c46dfa18e6ac5c15c1c18b43`); commit bằng chứng sau
đó kèm sáu golden PNG đã review và tạo lại. Manifest ghi hash source,
fixture, font, lock, PNG trước/sau và các golden mới. Owner đã chốt ảnh
đối chiếu palette: phân cấp/geometry gần Overleaf, **tím #6D28D9 /
lavender #C4B5FD từ logo Typeset**, không dùng xanh lá Overleaf. Giữ
nguyên logo đang có và dependency theme dùng chung.

## Kiểm chứng local thật

| Kiểm chứng | Kết quả quan sát |
|---|---|
| Test focused VUX-1 mới | **9/9**: role resolve/composite, primary/outline/ghost/split/selected/disabled/focus được vẽ thật, focus bàn phím menu, thao tác chevron AT không kích hoạt Compile/nút chính, Stop/danger đúng nghĩa, chọn source và Visual gập giữ màu glyph cũ, TextEdit fallback và caption đã sửa |
| Geometry Code/split mặc định production | **24/24** ca AccessKit compact, cùng harness VUX-0a, EN/VI, sáng/tối, 900×600 và 1024×768 logic tại 100/125/150% |
| Raster Code/split mặc định production | **32/32** PNG Vulkan/lavapipe thật, cùng trạng thái/fixture VUX-0a và kích thước logic/vật lý; Rust test 10,09 s, tổng fixture→PNG encode theo ca 9,815 s (230–527 ms), không phải latency native |
| Test spelling hai editor hiện có | 1/1 pass |
| Clippy nghiêm ngặt | `--workspace --all-targets --locked --offline -j1 -- -D warnings` pass |
| Filter snapshot thường **sau update golden đã review** | 22/22 test (11 engine, 11 UI gồm tám phép so ảnh thật), không cờ update, cả hai backend editor và sáu tên golden pass |

Inventory phát hiện: engine 372, project 37, UI **443** (VUX-0a 432 +
chín test mới + hai test tách sáng/tối độc lập). 24/32 là các ca tham số
của một Rust test thường và một test ignored được chạy rõ ràng, không
phải 56 test mới. Full security gate và CI khác các kiểm tra focused này;
chưa khẳng định QA native hay release sign-off.

## Điều thay đổi trên ảnh

Đã inspect tất cả 32 ca trước/sau tương đương trong tám contact sheet.
Ảnh cuối tương đương pixel với ảnh VUX-1 đầu tiên owner đã xem:
**31/32 hash PNG giống hệt, một pixel chênh một đơn vị channel ở PNG còn
lại, không pixel vượt ngưỡng channel snapshot**. Hash cuối là bằng chứng
chính thức. Harness vẫn kiểm cùng hash PDF fixture, bytes source/config,
revision, buffer sạch, một trang Unverified, texture đọc hiện hành thật,
build trust và autosave. Không dùng dự án người dùng, chạy compiler,
credential/network, chụp desktop native hay ảnh tham chiếu riêng. Giấy
PDF vẫn trắng ở Dark mặc định. Source ở khung hẹp còn wrap nhiều như
trước; VUX-2 mật độ và trạng thái VUX-0b vẫn tách riêng.

Trong cả 32 PNG, màu trội lấy mẫu thật bên trong bounds AccessKit của
Recompile/Code từ xanh `#1B77D7` thành `#6D28D9` sáng hoặc
`#C4B5FD` tối. Visual không active từ xám `#CCCCCC` / `#6B6B6B`
sang nền `#E9E0FB` / `#4A3A63`. Neutral tint thương hiệu, marker chọn,
viền/focus dễ đọc, primary pill và góc neutral nhỏ hơn là chủ ý; không
đổi warning/error/diff ngữ nghĩa, màu glyph syntax, giấy/vùng chọn PDF
chỉ để khớp thương hiệu. Tỷ lệ pixel có channel chênh >40 so với VUX-0a
là 0,91–3,14%; chỉ mô tả raster, không phải tolerance mới.

Cả 11 bounds có tên ở mỗi 24 ca compact giống hệt. Tại 1366/1920,
History/Layout có nhãn mỗi nút hẹp hơn 16 điểm logic; History ở góc phải
dịch mép trái 32, Layout 16. Tại 1920, More dịch trái 12 điểm. Đó là
quy tắc padding craft hiện có (max pad thường và bán kính + gap) khi
nút neutral đổi từ capsule sang góc control 4 điểm, không đổi đường
lệnh, chiều cao hàng hay cách cấp phát toolbar. Bounds có tên khác giống
hệt, chưa thấy chồng/clipping rõ trong các frame đối chiếu. Pixel ngoài
trong suốt vẫn không chứng minh border OS hay gutter resize native.

### Phát hiện và sửa regression title ở nhánh native-decoration

So golden editor/setup thật lần đầu thấy `hello` → `he…` dù khung
native-decoration rộng 1280 điểm. Cache width response bị constraint
tạo vòng lặp thu hẹp do padding Ghost đổi. Bản sửa cuối chỉ đo
**đúng Button kit thật** intrinsic không cấp phát/bắt input lần hai và
vẽ vào rect giữa có giới hạn. Đo đúng face nút nhóm phải cộng spacing/
khoảng an toàn làm tròn và lấy cursor nhóm menu trái; giữ thứ tự focus
native cũ, ưu tiên căn giữa và cap width. Không đổi caption integrated,
handler hay lifecycle cửa sổ. Thiếu chỗ thật thì title có tên đầy đủ cho
AT được elide; nếu chỉ vừa icon, dùng Folder có tên/tooltip đầy đủ mở cùng
menu. Không tạo vùng bấm vô hình khi icon cũng không đủ chỗ an toàn.
Không cache hay preference mới.

Test kittest tổng hợp thật cuối kiểm hai theme/ngôn ngữ, 1280/900,
chuyển scale 100→150→100%, nhiều frame ổn định: đủ chỗ hiện đủ `hello`,
title dài elide thật và bounds clip đúng, chín target menu/button caption
có tên không chồng từng cặp theo thứ tự cây trái→title→phải,
Help→Tab→title→Enter, kích hoạt AT thật với title dài và Folder icon
vừa khung hẹp có tên đầy đủ. Bytes source/config, revision và dirty
không đổi. Crop golden thật trước sửa và cuối xác nhận `hello` trở lại;
snapshot editor/setup nay độc lập assert title ngắn được vẽ và không
clip trước render. Đây là test **nhánh native-decoration trong harness
tổng hợp**, không phải window manager, AT/IME/DPI hệ điều hành thật.

## Review golden đã duyệt

Ban đầu cả sáu snapshot committed khác như dự kiến; hai backend editor
có phép so độc lập. Tám test chạy `REQUIRE_SNAPSHOTS=1` không cờ update,
fail **chỉ** so pixel với ngưỡng cũ, không fail guard vẽ title. Đã inspect
tám cặp trước khi duyệt update rõ ràng. Số pixel chênh channel >40 trước
update thực tế:

| Golden | Kích thước | Pixel đổi (>40) |
|---|---:|---:|
| editor-dark | 1280×720 | 13.445 (mỗi backend) |
| editor-light | 1280×720 | 14.817 (mỗi backend) |
| gallery-dark | 1280×1000 | 105.719 |
| gallery-light | 1280×1000 | 43.172 |
| setup-list-dark | 1280×720 | 2.861 |
| setup-confirm-light | 1280×720 | 6.692 |

Khác biệt do màu, phân cấp button và metric neutral chủ ý; chữ trust,
URL/hash/thông tin setup, status và danger vẫn hiện. Cặp backend không có
pixel vượt ngưỡng ở cả hai theme (chênh channel max 9 tối / 8 sáng).
Tách test editor/setup tuần tự cũ để thấy cả hai theme khi một ca fail,
giữ fixture/ngưỡng. Update đã duyệt chỉ đổi đúng sáu PNG, giống hệt byte
ảnh LineEditor tối/sáng và bốn ảnh gallery/setup đã inspect độc lập.
So với ảnh classic editor đã review cũng không pixel vượt ngưỡng.
Snapshot thường serial pass lại với update unset; manifest có mọi hash
cũ/ảnh review/golden mới. Không đổi raster khác, threshold, renderer,
build flag hay gate.

Tái lập 24/32 ca đối chiếu theo lệnh [baseline VUX-0a](VUX0A-BASELINE.vi.md)
trên đúng source đã test, một cargo job, thư mục `target/vux0a-*` riêng
mới/rỗng 0700, state/cache tạm riêng và không chạy GPU concurrent; dùng
Vulkan ICD local/font bundled như cũ. Tạo lại golden đã duyệt đúng một lần
bằng `UPDATE_SNAPSHOTS=1` sẵn có; so thường dùng `REQUIRE_SNAPSHOTS=1`
không update. Không tạo golden mới từ lỗi chưa review. PNG đối chiếu,
ảnh so và log thô giữ riêng trong ignored output (không track).
VUX-0b các trạng thái khác, nghiệm thu platform thật, VUX-2 đến VUX-6
và M1a/M1b/M2 vẫn tách biệt; không hàm ý deploy, release sign-off,
dependency/quyền/persistence hay hành vi sản phẩm mới.
