# VUX-4 History R0 — baseline màn hình thật trên fixture tổng hợp

[English](VUX4-HISTORY.en.md) · [Roadmap visual](OVERLEAF-UX-ROADMAP.vi.md)

**Trạng thái:** candidate chỉ test; còn chờ chạy thực và ảnh bằng chứng. Không đổi runtime/giao diện History trong R0; giữ pane bo góc tách biệt và bảng màu logo Typeset. PR UI riêng sau khi đo và review; không mở rộng restore, storage, checkpoint, source hoặc quyền.

Fixture riêng dùng LineEditor mặc định production và PDF local kiểm tra thật, tạo ba version nguồn lưu bằng history.capture/list/label cũ. Version 2 có label; một tệp chỉ có ở Version 3. Vắng tệp ở phía kia không phải bằng chứng tạo/xóa. Nạp lại nguồn active sạch rồi thêm buffer Current chưa lưu; phân biệt đĩa và snapshot.

- 28 ca geometry có dữ liệu: 900×600/1024×768 logic ở 100/125/150%, EN/VI sáng/tối; 1920×1080 ở 100% cả ngôn ngữ/theme. Ghi AT và hit rect bị clip thật, text vẽ/clip đầy đủ hay không, header, vùng hàng file/timeline và clip cuộn diff. History hiện không có footer riêng, ghi khoảng hàng timeline cuối đến đáy viewport thay vì giả lập footer. Quan sát âm là quan sát, không tuyên bố pass hình học.
- Tám ca compact/wide chuột và bàn phím thật: From/To qua timeline, ID ổn định sau filter Labels/Refresh, gõ thêm/đổi label rồi Cancel/Escape (không Save), **chỉ mở xác nhận restore** đúng To rồi Cancel, chọn file chỉ một phía, Current dirty/Refresh current tường minh không có Restore, Back hoặc Escape. Kiểm revision, buffer/dirty/caret, đĩa, nội dung/danh sách snapshot và định danh PDF không đổi.
- Opt-in 32 ảnh Vulkan thật: năm trạng thái 900×600 (diff lưu, filter label/đổi label, dirty Current, file một phía, chỉ xác nhận restore) × bốn ngôn ngữ/theme, bốn diff rộng, tám diff compact ở 125/150%. Chỉ chụp fixture tổng hợp vào thư mục ignored riêng mới; không đổi snapshot/golden. Giữ nguyên test fail-closed thiếu snapshot/nội dung một phía; nghiệm thu title bar History native tách riêng.

Không tuyên bố đạt WM/IME/trợ năng native, không restore thật, ghi nguồn ngoài setup fixture, compiler, mạng hay dự án người dùng.
