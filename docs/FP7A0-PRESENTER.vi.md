# FP7a-0 — vòng đời Presenter hiện có (R2)

Chỉ sửa Presenter toàn màn hình hiện có; không triển khai cửa sổ PDF phụ không
toàn màn hình của FP7. Giữ một renderer/worker PdfPane, điều khiển, cửa sổ
fullscreen, menu Present và phím điều hướng. Không thêm tiến trình, dependency,
loại cửa sổ mới, lưu vị trí/kích thước, quyền trust/build, ghi source, export,
clipboard, annotation hay mạng.

Trước đây cờ presenting không gắn với phiên mở; khi đổi dự án/main thành công,
cửa sổ cũ có thể hiển thị PDF của dự án khác. ID cố định không phân biệt hai
lần mở liên tiếp. Hủy hộp thoại đóng/chuyển dự án có bản nháp không được tự
đóng Presenter.

## Bốn kiểm tra rủi ro

1. **Dữ liệu không tin cậy:** danh tính dự án/gốc/main, đường dẫn và nội dung
   PDF, kết quả chậm/hủy/lỗi/đang tải, sự kiện đóng/phím thuộc các lần mở khác
   nhau. Present chủ động yêu cầu PDF đã chấp nhận được kiểm chứng (pin tệp,
   fingerprint, display generation); đang tải hoặc tải lỗi không mở Presenter
   mới bằng pixel cũ.
2. **Ranh giới:** mỗi lần mở có ID cửa sổ tạm duy nhất và PDF đã chấp nhận.
   Kiểm tra lại gốc/main đã pin và generation/Arc/digest trước khi vẽ. Chỉ
   luồng chấp nhận PDF bình thường cập nhật bằng chứng trong cùng dự án/main
   thực tế. Kiểm tra danh tính dự án hẹp chỉ cho phép hiển thị pixel cũ đã
   render khi đang tải/lỗi cùng dự án, không cấp quyền đọc tệp, SyncTeX,
   export hay coi PDF là hiện hành. Không mở đường dẫn PDF tùy ý, không thêm
   loader; giữ giới hạn race F07 hiện có.
3. **Mất/rò dữ liệu:** vô hiệu hóa/đóng đúng cửa sổ đã mở khi đổi dự án/main
   thực sự, Dashboard/History hay quit đã duyệt, trước khi chấp nhận PDF mới;
   giữ nguyên nếu mở thất bại/hủy release nháp. Không đóng ROOT/lần mở sau.
   PDF cũ cùng dự án có cảnh báo rõ khi đang tải/lỗi, PDF trên đĩa chưa xác
   minh/nguồn cũ có cảnh báo hiện có; note/overlay vẫn kiểm chứng generation
   và freshness. Escape khi hộp thoại nháp thuộc hộp thoại; phím trang/Escape
   Presenter trên root bình thường giữ nguyên. Chỉ nhận Escape không modifier
   hay Cancel chưa dùng sau điều khiển root trên đúng lần mở; Settings, palette,
   popup, ô nhập và hộp thoại nháp không lan sự kiện. ID ô nhập còn hoạt
   động từ lần vẽ root trước (gồm editor tài liệu hiện hành trong Code và
   Visual mặc định) chặn Escape làm egui nhả focus trước App::ui; không lưu
   lâu dài, Escape mới không có ô nhập giữ focus vẫn dùng được. Cửa sổ phụ có focus
   được đóng chính nó khi root đang chờ xác nhận, không trả lời xác nhận ấy.
   Callback nhúng không nhầm
   phím/Close của root thành cửa sổ phụ. Không thay đổi source, clipboard,
   annotation, export hay trust.
4. **Test:** PDF A/B và thay thế cùng dự án tổng hợp riêng có text thực sự đã
   parse; kết quả chậm/hủy/lỗi/đang tải, byte nguồn giữ nguyên, hủy/duyệt đổi
   dự án nháp và quit root, đổi main cùng gốc, Dashboard/History/đóng project
   tab đang dùng, mở lỗi; replay ID đóng cũ, phím trang/Escape root và cảnh báo
   có tên AccessKit; Settings/palette/ô source có focus (Code, Visual mặc
   định và TextEdit fallback), Escape root có/không modifier, Cancel raw/intent qua viewport phụ tổng hợp khi root chờ xác nhận. Test gốc thay thế/main khác phân biệt danh tính dự án với
   quyền tệp hiện hành; giữ test provenance note SyncTeX tổng hợp hiện có.

## Nghiệm thu và rollback

Chạy test engine/UI Presenter, full security gate, review độc lập và hai CI
xanh trên SHA chính xác. Test headless/parser/cửa sổ nhúng không chứng minh
cửa sổ native thật mở/đóng/focus đúng. Nghiệm thu native riêng trên Linux
X11/Wayland, Windows, macOS: vào/ra fullscreen, monitor/DPI, hủy/duyệt close
và quit, đổi project/main, cảnh báo PDF cũ và note hiện hành, phím/AT thực,
worker shutdown. Không suy diễn giới hạn RAM/độ trễ renderer.

Rollback revert toàn slice (ranh giới app/test), không migration/lưu state
Presenter, không dọn PDF, source, recovery/history. Giữ hành vi PDF/Presenter
đã phát hành và QA native còn mở. FP7a-1 cửa sổ PDF phụ là quyết định R3 riêng,
không được tự suy ra từ slice này.
