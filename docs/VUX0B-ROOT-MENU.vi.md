# VUX-0b2b — sáu menu gốc của trình soạn thảo trước khi nhóm lại

[English](VUX0B-ROOT-MENU.en.md) · [Lộ trình giao diện](OVERLEAF-UX-ROADMAP.vi.md) ·
[Minh chứng trạng thái trình soạn thảo](VUX0B-EDITOR.vi.md) · [Bảng đối chiếu lối vào M0](OVERLEAF-MENU-LEDGER.vi.md) ·
[Manifest minh chứng](VUX0B-ROOT-MENU.manifest.json)

**24/12/2026, R0 chỉ kiểm thử/minh chứng.** Nháp ban đầu theo main
`d2bfd1ca9da294eda1f84d27c16d8d7f98b88cd8` (M1a2 / PR67);
chạy thực tế trên main `b54085bbc1243ed1fea98fcdf5ee5bc93a7062b8`
(PR70), harness đã chạy đúng `756a02811cab33c855f9db7c3a97330ae7ccd2ce`.
Không thêm menu, đổi điều kiện, nhóm lại hay tạo ID lệnh; không đổi
kiểm thử guard M1a, mã sản phẩm, dependency hay golden cũ.
Đây là baseline quan sát, không phải nghiệm thu menu.

## Kết quả thực tế

| Phần | Ca | Kết quả |
|---|---|---|
| Kiểm thử thường | LaTeX, 900×600/1024×768 logical × EN/VI × sáng/tối × 100/125/150% = 24; thêm 1920×1080 × EN/VI × sáng/tối @100% = 4 | 28/28 ca |
| Kiểm thử riêng | 900×600 @125%, EN sáng và VI tối, mỗi cấu hình cho Typst và dự án LaTeX không có tài liệu đang hoạt động = 4 | 4/4 ca |
| Minh chứng renderer thật, test ignored chủ động | Sáu menu gốc trình soạn thảo (File, Edit, Insert, View, Format, Help) × 900 EN sáng, 900 VI tối, 1920 EN tối, 1920 VI sáng, tất cả @100% | 24/24 PNG |

Lần chạy thường cuối **2 pass, 0 fail, 1 ignored, 458 UI filtered**,
23,42 s; renderer ignored chạy riêng **1 pass, 0 fail, 460 UI
filtered**, 8,95 s. Clippy workspace strict all-target exit 0.
Inventory phát hiện thực tế: engine 372, project 37, UI 461
(trước 458 + hai test thường và một ignored). Các ca tham số không
phải test Rust riêng. Full gate/CI/merge và QA native tách riêng.
Lần chạy thường đầu cả hai test fail ở kiểm tra con trỏ View→
Command palette đầu tiên (LaTeX và Typst). Chỉ sửa test để ghi
riêng lỗi hiện hữu và kiểm chứng lối AT thật; không sửa sản phẩm
hay tuyên bố con trỏ thành công.

Mỗi ca kiểm tra đủ sáu menu (32 × 6 = 192 bản ghi). Đây không phải
bộ menu Dashboard. Fixture dùng mẫu LaTeX tổng hợp đã theo dõi trong
repo hoặc nguồn Typst tổng hợp ngắn, Code LineEditor mặc định của
sản phẩm, Split, caption headless tích hợp và pane bo góc; không
build trust, autosave hoặc build-on-save. PDF văn bản một trang
tất định được nhận cùng texture hiện hành thật và trạng thái
**Unverified**, không phải kết quả biên dịch. Trạng thái không có
tài liệu đóng một tab tổng hợp sạch, giữ dự án và PDF đã nhận,
khác Dashboard/không dự án.

## Dữ liệu đo

Test mở menu thật bằng con trỏ, duyệt cây AccessKit giữ lại và đối
chiếu ID thật với bản ghi widget thu trong cùng UI pass. Pass đã
hoàn tất cuối cung cấp biên widget và hình chữ nhật tương tác đã
cắt, chuyển sang điểm logical toàn cửa sổ. Nhãn menu gốc phải
duy nhất, bật và không chồng lấn trên cùng hàng; kiểm tra các hàng
có nhãn và trạng thái bật/tắt theo mã hiện tại, gồm ngoại lệ Typst
và không tài liệu. Bản ghi lưu role, tên trợ năng đầy đủ, ID AT và
biên, biên widget, vùng hit đã cắt, trạng thái bật, nhận click,
focus, biên popup và viewport tại lúc mở menu ban đầu. Cờ nằm
trọn trong clip hoặc focus chỉ qua AT **không** khẳng định văn
bản nhìn thấy đầy đủ, phần tử trên cùng hay có thể click. Lối vào
an toàn bằng con trỏ đòi hỏi vùng hit đầy đủ và phản hồi hover
thật trước click. Hàng cũ bị cắt/không tới được ghi riêng, không
coi là click thành công. Đuôi Quit cũ trong menu File đã giới
hạn chiều cao vẫn bắt buộc kiểm thử cuộn/hover thật (không kích
hoạt Quit sạch).

| Menu | Lối vào an toàn khi tới được; không thêm hành vi |
|---|---|
| File | 32/32 cuộn/hover thật tới đuôi Quit, focus New file in project root về vùng nhìn, mở dialog New file thật và Cancel |
| Edit | 30/30 dùng con trỏ thật mở trường Find có tên, Escape đóng; 2/2 không tài liệu bị tắt |
| Insert | 32/32 Snippets và 30/30 Symbol LaTeX mở bằng con trỏ rồi Escape; không chèn snippet/symbol |
| View | Con trỏ→Command palette không mở sau click **32/32**; click AT thật riêng mở rồi Escape đóng **32/32**; 32/32 xem submenu Language (hai lựa chọn), không chọn |
| Format | 30/30 chỉ focus Bold; 2/2 không tài liệu gửi AT click đến hàng đã tắt và kiểm tra không có tác động |
| Help | 28/28 Keyboard shortcuts (compact), 4/4 About (wide), con trỏ thật rồi Escape |

Sau mỗi menu của ca thường, kiểm tra đường dẫn/nội dung tài liệu,
dirty flag, tài liệu đang hoạt động, revision engine, identity/
generation PDF đã nhận, DPI logical/theme/locale và tập file cùng
byte fixture dự án tổng hợp không đổi. Test không mở picker, MCP,
provider hay compiler; không sửa nguồn, tùy chọn hoặc Quit sạch.
Các test M1a thật về dirty Quit/Cancel, recovery, thư mục được chọn
và thư viện không dự án vẫn bắt buộc độc lập. Không dùng dự án
thật, cửa sổ OS, không tuyên bố native IME/AT, thời gian bàn phím
hay hiệu năng.

## Hình học quan sát và duyệt ảnh

Cả 192 inventory ban đầu có sáu mục menu gốc duy nhất, bật,
cùng hàng với vùng hit đã cắt dương và không chồng nhau. Số hàng
và trạng thái bật đúng điều kiện hiện tại; ở build không phải Windows:

| Menu | Số hàng LaTeX (Typst) | Cao popup đo được, point | Ban đầu không nằm trọn clip |
|---|---:|---:|---|
| File | 23 (23) | 400 | 11 ở mọi 32 ca, có cuộn giới hạn; ban đầu từ Word count đến Quit |
| Edit | 15 (15) | 516 | 0 ở mọi ca |
| Insert | 17 (11) | 580 (362) | 0 ở mọi ca |
| View | 27 (26) | 974 (942) | 11 ở 900 LaTeX/không tài liệu, 6 ở 1024 LaTeX, 10 ở 900 Typst, 0 ở 1920 |
| Format | 15 (12) | 529 (420) | 0 ở mọi ca |
| Help | 4 (4) | 138 | 0 ở mọi ca |

Sáu popup ban đầu đều rộng 599,625–600 point logical (kể cả Help
bốn hàng). Cuộn wheel/hover thật đến đuôi File pass cả 32 ca,
không chỉ hiện diện AT. Popup View cũ không giới hạn vượt viewport
logical ở cả 28 ca compact/riêng; 900 EN sáng có biên thật
(176, 0)–(776, 974) trên viewport 900×600. Ở 900 LaTeX, hàng đầu
không nằm trọn clip là Project and outline; phần sau gồm breadcrumbs,
equation preview, system title bar, zoom/present/fit và điều hướng/
SyncTeX bị cắt. Ở 1024 LaTeX đuôi bị cắt bắt đầu Zoom out. Ở 900
Typst đuôi tương ứng 900 không có hàng SyncTeX chỉ LaTeX. Không
tuyên bố mọi lối con trỏ/bàn phím đến được từ biên ban đầu; lối
chưa thực hiện vẫn chưa kiểm thử, không đánh dấu hoạt động.

Click con trỏ mở View→Command palette không giữ palette mở ở mọi
ca dù menu báo hover thật. Thứ tự render và kiểm tra click ngoài
trong `palette.rs` phù hợp với việc bị đóng ngay bởi cùng click
ngoài đó; hành động AT riêng không có click con trỏ đó. Không gửi
Enter vào palette (lệnh đầu có thể build). Giữ đây là mục R1 riêng,
không phải nhóm lại hay đổi điều kiện lệnh.

Đã xem cả 24 PNG qua sáu contact sheet vùng popup thật, cùng ảnh
compact đầy đủ đại diện. Thấy style bo góc/tím hiện tại, nhiều
khoảng trống hàng, viewport File cuộn giới hạn lúc đầu, Insert
gần kín cao ở 900, đáy View mất ở 900 nhưng thấy ở 1920. Tên trợ
năng không chứng minh văn bản nhìn vừa hoặc hit đầy đủ. Đây là
quan sát baseline để làm menu hẹp/giới hạn và sửa click palette ở
thay đổi riêng; không đổi hàng menu, ID lệnh, nhóm, hành động mới
hay guard ở đây. Khi làm phải giữ test reachability và Cancel M1a.

## Minh chứng riêng tư, tái lập được

Dùng cùng profile offline test/GPU tuần tự độc quyền như
[VUX-0b1](VUX0B-EDITOR.vi.md). Hai test thường là
`vux0b2b_root_menu_control_matrix` và
`vux0b2b_root_menu_typst_and_no_active`. Chạy riêng test ignored
`vux0b2b_root_menu_pictures` với thư mục ignored mới, riêng tư:

```sh
mkdir -p target
export VUX0B_ROOT_MENU_PICTURES="$(mktemp -d "$PWD/target/vux0b-root-menu-XXXXXX")"
chmod 700 "$VUX0B_ROOT_MENU_PICTURES"
export REQUIRE_SNAPSHOTS=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_NET_OFFLINE=true
unset UPDATE_SNAPSHOTS
cargo test --workspace --lib --locked --offline -j1 \
  vux0b2b_root_menu_pictures -- --ignored --test-threads=1 --nocapture
```

Test ignored yêu cầu thư mục rỗng riêng tư, không UPDATE và renderer
thật. Đã tạo plan, fixture PDF tất định và 24 cặp PNG/JSON không ghi
đè file có sẵn. [Manifest](VUX0B-ROOT-MENU.manifest.json) đối chiếu
32 dòng pass control, 192 inventory và header/kích thước/hash 24 PNG,
nhóm hình học và kết quả lối vào an toàn. Ghi hash log lần fail đầu
và lần sửa chỉ test, hash nguồn test/lock/fixture/font và profile
Vulkan/lavapipe headless được cấu hình (không liệt kê adapter riêng).
Tổng thời gian từ fixture tới PNG đã encode 8,537 s không phải hiệu
năng gõ/resize hay latency native. Ảnh, log, contact sheet, fixture
thô giữ riêng dưới output ignored. Không golden mới, không đổi ngưỡng
và không xác nhận native clipping, accessibility hay QA phát hành.
