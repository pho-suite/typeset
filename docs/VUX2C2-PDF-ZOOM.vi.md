# VUX-2c2 — Menu thu phóng PDF (cải thiện nhỏ R1)

**Trạng thái:** ứng viên riêng; chưa chạy kiểm thử thực tế và chưa có ảnh đối chiếu. Tách biệt với [baseline VUX-0b3](VUX0B3-PDF-TOOLBAR.vi.md) lịch sử; giữ nguyên 28 ca điều khiển / 36 PNG, commit nguồn và manifest đã ghi nhận.

## Lý do và phạm vi

Baseline ghi nhận các hàng menu zoom có vùng nhấn đầy đủ rộng 586,0 điểm logic (585,625 ở 125%); 0/28 ca điều khiển và 0/16 ảnh menu trả focus về nút mở sau Escape. Giữ nguyên bảng màu, các pane bo góc/tách biệt, title/caption, Compile/Stop/log/export, hàng PDF Find (PR70), các thao tác trực tiếp và trong menu.

- Chỉ menu zoom đặt độ rộng ban đầu vừa phải. Đo nhãn dịch EN/VI và phím tắt bằng galley thực tế của menu, chừa cột dấu, lề phải và khoảng cách; giữ chiều rộng hàng tối thiểu 248 điểm và dành chỗ cho thanh cuộn hiện có. Giữ vị trí neo, chiều cao/cuộn dọc, thứ tự hàng, ô nhập, xử lý 25–400%, fit/điều hướng/preset, đường dẫn và điều kiện bật Copy/Annotate.
- Khi đúng popup này đang mở và không có hộp thoại hoặc palette sở hữu Escape, xử lý Escape raw/window/routed hiện có, chỉ đóng popup này và yêu cầu focus về nút mở hiện có. Chặn cùng lần Escape khỏi đóng hàng PDF Find riêng; lần nhấn tiếp theo giữ hành vi Find cũ. Bấm bên ngoài hoặc chọn thao tác không yêu cầu đưa focus về nút mở.
- Không đổi menu chung, engine, đường dẫn, nguồn/recovery, build trust, worker/generation/freshness, kiểm tra PDF export, annotation hay quyền. Sự khác biệt giữa trạng thái nút Export và guard sau khi hủy tải preview cũ mà baseline ghi nhận vẫn là phạm vi riêng.

## Kiểm thử cần chạy

1. Lặp lại 28 ca điều khiển gốc, yêu cầu trả focus khi Escape, vùng Area popup thực rộng 248–310 điểm logic, hàng có vùng tương tác đầy đủ rộng 232–290 điểm, nhãn vẽ nguyên vẹn không ellipsis và phím tắt không đè lên nhãn. Giữ các thao tác cuộn chuột thật tới 400% và bấm preset, Copy/Annotate, tải có kiểm tra bản cũ/mới, Cancel/Retry/chọn cũ bị từ chối và bất biến nguồn/đĩa.
2. Bổ sung compact 900×600 ở 150%, EN/VI, Light/Dark: focus và nhập thật vào ô zoom, 125% và 87,5% hợp lệ, 401% không hợp lệ, hủy 150% chưa gửi không đổi tỷ lệ, Escape ở ô nhập và hàng menu trả focus mà không đóng truy vấn PDF Find đang mở; Escape tiếp theo đóng Find; bấm chuột bên ngoài đóng popup mà không trả focus về zoom. Kiểm tra generation/key và toàn bộ guard fixture/nguồn.
3. Lặp lại đúng kế hoạch 36 ảnh tổng hợp trong thư mục riêng mới; yêu cầu focus sau Escape ở 16 ảnh popup. Ghi độ rộng/hình học/hash đo được, xem đối chiếu nhãn, mật độ, cắt xén, toolbar, preview cũ và hình pane không đổi. Chạy snapshot thường, không tạo lại golden; chỉ đổi golden nếu được kiểm tra và duyệt riêng. Giữ manifest R0 lịch sử của trạng thái trước.

Ứng viên này chưa phải bằng chứng kiểm thử đạt. Không tuyên bố đạt QA bàn phím/AT/DPI/compositor native, chạy compiler, hiệu năng nhiều trang hoặc giải quyết các nơi xử lý Escape không liên quan.
