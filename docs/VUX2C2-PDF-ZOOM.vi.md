# VUX-2c2 — Menu thu phóng PDF (cải thiện nhỏ R1)

**Trạng thái:** các test tập trung và ảnh đối chiếu trước/sau đã đạt; gate tích hợp, review độc lập, CI và nghiệm thu native là các bước riêng. Tách biệt với [baseline VUX-0b3](VUX0B3-PDF-TOOLBAR.vi.md) lịch sử; giữ nguyên 28 ca điều khiển / 36 PNG, commit nguồn và manifest đã ghi nhận.

## Lý do và phạm vi

Baseline ghi nhận các hàng menu zoom có vùng nhấn đầy đủ rộng 586,0 điểm logic (585,625 ở 125%); 0/28 ca điều khiển và 0/16 ảnh menu trả focus về nút mở sau Escape. Giữ nguyên bảng màu, các pane bo góc/tách biệt, title/caption, Compile/Stop/log/export, hàng PDF Find (PR70), các thao tác trực tiếp và trong menu.

- Chỉ menu zoom đặt độ rộng ban đầu vừa phải. Đo nhãn dịch EN/VI và phím tắt bằng galley thực tế của menu, chừa cột dấu, lề phải và khoảng cách; giữ chiều rộng hàng tối thiểu 248 điểm và dành chỗ cho thanh cuộn hiện có. Giữ vị trí neo, chiều cao/cuộn dọc, thứ tự hàng, ô nhập, xử lý 25–400%, fit/điều hướng/preset, đường dẫn và điều kiện bật Copy/Annotate.
- Khi đúng popup này đang mở và không có hộp thoại hoặc palette sở hữu Escape, xử lý Escape raw/window/routed hiện có, chỉ đóng popup này và yêu cầu focus về nút mở hiện có. Chặn cùng lần Escape khỏi đóng hàng PDF Find riêng; lần nhấn tiếp theo giữ hành vi Find cũ. Bấm bên ngoài hoặc chọn thao tác không yêu cầu đưa focus về nút mở.
- Không đổi menu chung, engine, đường dẫn, nguồn/recovery, build trust, worker/generation/freshness, kiểm tra PDF export, annotation hay quyền. Sự khác biệt giữa trạng thái nút Export và guard sau khi hủy tải preview cũ mà baseline ghi nhận vẫn là phạm vi riêng.

## Kết quả trên base PR71

[Manifest bằng chứng](VUX2C2-PDF-ZOOM.manifest.json) ghi đúng cây trước (`bb8eca6`), sau (`3203db0`), hash log và từng ca. Cả hai dựa trên main `ed282eb`, cùng byte fixture, cùng ngôn ngữ/theme/tỷ lệ/kích thước và trình render Vulkan phần mềm. Manifest VUX-0b3 lịch sử giữ nguyên, không thay cho bộ ảnh trước trên cùng base.

| Nội dung | Kết quả |
|---|---|
| 28 ca điều khiển: 24 compact, 4 rộng | Escape trả focus về nút mở 28/28 sau, 0/28 trước. Các đường Copy/Annotate cũ, cuộn và bấm 400% bằng con trỏ, Cancel/Retry có kiểm tra, từ chối lựa chọn cũ và bất biến nguồn/đĩa đều đạt. |
| 4 ca nhập Zoom (EN/VI, sáng/tối, 900×600 ở 150%) | Nhập thật 125% và 87,5%; từ chối 401%, hủy 150% chưa gửi. Escape từ ô nhập và hàng menu trả focus Craft/AT thật về nút, Enter ngay mở lại. Lần Escape đầu giữ truy vấn Find; lần riêng tiếp theo đóng Find. Bấm ngoài đóng popup nhưng không trả focus về Zoom. |
| 36 cặp ảnh, 7 trạng thái PDF | Hàng nhấn thực rộng 585,625–586 → 249,625–250 điểm logic; vùng popup sau rộng 264 điểm. Cả 16 ảnh có popup thay đổi, 16/16 trả focus khi Escape so với 0/16 trước. Nhãn các hàng đang thấy và bấm được giữ đủ, không đè phím tắt. |
| 20 ảnh khác | 16 PNG giống hệt từng byte; bốn ca preview cũ đang tải chỉ khác viền focus nút 100% (pixel x807–871, y58–77) vì fixture chủ động nhấn Escape sau khi kiểm tra Annotate bị khóa. Không đổi style pane. |
| Kiểm tra khác | Regression Find compact/target cũ PR70 và Clippy nghiêm ngặt toàn workspace, mọi target đều đạt ở cả hai cây. Bộ snapshot UI: 11/11 (8 so ảnh, 3 trạng thái workspace); yêu cầu renderer, không tạo lại golden. |

Đã xem toàn bộ 36 cặp: popup compact nằm sát toolbar PDF thay vì phủ pane Code. Preview cũ, thứ tự nút, trang và các pane bo góc tách biệt giữ nguyên. Hình học toolbar, generation/key PDF, selection, điều kiện bật/tắt và bất biến fixture khớp ở từng ca.

Để chạy lại, dùng fixture riêng và cấu hình Vulkan cố định trong [VUX-0b3](VUX0B3-PDF-TOOLBAR.vi.md) trên từng cây. Chạy `vux0b3_pdf_toolbar_geometry_and_controls`, `vux2c2_zoom_field_cancel_and_find_ownership` (chỉ bản sau), `vux2c_pdf_find`, rồi chạy riêng test ignored `vux0b3_pdf_toolbar_pictures` trong thư mục riêng **mới**. Bật `REQUIRE_SNAPSHOTS=1`, không đặt `UPDATE_SNAPSHOTS`; so theo ID từng ca, không theo thời gian chạy. Kết quả tổng hợp, offscreen này không thay cho QA bàn phím/AT/DPI/compositor native, compiler thật hay hiệu năng PDF nhiều trang.
