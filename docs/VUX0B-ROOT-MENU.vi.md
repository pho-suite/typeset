# VUX-0b2b — sáu menu gốc của trình soạn thảo trước khi nhóm lại

[English](VUX0B-ROOT-MENU.en.md) · [Lộ trình giao diện](OVERLEAF-UX-ROADMAP.vi.md) ·
[Minh chứng trạng thái trình soạn thảo](VUX0B-EDITOR.vi.md) · [Bảng đối chiếu lối vào M0](OVERLEAF-MENU-LEDGER.vi.md)

**R0, chỉ kiểm thử/minh chứng.** Bản nháp theo main
`d2bfd1ca9da294eda1f84d27c16d8d7f98b88cd8` (M1a2 / PR67).
Không thêm menu, đổi điều kiện, nhóm lại hay tạo ID lệnh; không đổi
kiểm thử guard M1a, mã sản phẩm, dependency hay golden cũ.
Chưa thực thi và duyệt ảnh; ma trận dưới đây là phạm vi dự kiến,
không phải kết quả đã đo.

## Các ca dự kiến

| Phần | Ca |
|---|---|
| Kiểm thử thường | LaTeX, 900×600/1024×768 logical × EN/VI × sáng/tối × 100/125/150% = 24; thêm 1920×1080 × EN/VI × sáng/tối @100% = 4 |
| Kiểm thử riêng | 900×600 @125%, EN sáng và VI tối, mỗi cấu hình cho Typst và dự án LaTeX không có tài liệu đang hoạt động = 4 |
| Minh chứng renderer thật, test ignored chủ động | Sáu menu gốc trình soạn thảo (File, Edit, Insert, View, Format, Help) × 900 EN sáng, 900 VI tối, 1920 EN tối, 1920 VI sáng, tất cả @100% = 24 PNG |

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
| File | Cuộn/hover tới đuôi Quit, focus New file in project root về vùng nhìn, mở dialog New file thật và Cancel |
| Edit | Find mở trường có tên, Escape đóng; tắt khi không có tài liệu |
| Insert | Snippets và Symbol với LaTeX mở rồi Escape; không chèn snippet/symbol |
| View | Mở Command palette/Escape; xem lựa chọn submenu Language, không đổi ngôn ngữ |
| Format | Chỉ focus Bold; khi không có tài liệu gửi AT click đến hàng đã tắt và kiểm tra không có tác động |
| Help | Keyboard shortcuts (compact), About (wide), rồi Escape |

Sau mỗi menu của ca thường, kiểm tra đường dẫn/nội dung tài liệu,
dirty flag, tài liệu đang hoạt động, revision engine, identity/
generation PDF đã nhận, DPI logical/theme/locale và tập file cùng
byte fixture dự án tổng hợp không đổi. Test không mở picker, MCP,
provider hay compiler; không sửa nguồn, tùy chọn hoặc Quit sạch.
Các test M1a thật về dirty Quit/Cancel, recovery, thư mục được chọn
và thư viện không dự án vẫn bắt buộc độc lập. Không dùng dự án
thật, cửa sổ OS, không tuyên bố native IME/AT, thời gian bàn phím
hay hiệu năng.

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
thật. Tạo plan, fixture PDF tất định và 24 cặp PNG/JSON không ghi
đè file có sẵn. Log test thường giữ bản ghi. Ảnh, log, fixture thô
giữ riêng dưới output ignored. Số ca, giới hạn quan sát, duyệt ảnh và
hash thực tế phải bổ sung sau khi chạy; bản nháp này không xác nhận
native clipping, accessibility hay QA phát hành.
