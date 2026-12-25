# VUX6 R1: Escape trả focus về nút Layout

[English](VUX6-LAYOUT-FOCUS.en.md) · [Bằng chứng R1](VUX6-LAYOUT-FOCUS.manifest.json) · [Mốc R0 ban đầu](VUX6-FINAL-SYNTHETIC.vi.md)

Khi menu **Layout** trên thanh trên cùng đang mở, Escape đóng menu và đưa tiêu điểm bàn phím/trợ năng về đúng nút đã mở nó. Trong chế độ tập trung, Escape lần đầu chỉ đóng menu; nhấn lần hai mới thoát chế độ tập trung. Nhấp ra ngoài hoặc chọn cách bố trí không ép tiêu điểm quay về nút.

Chỉ xử lý Escape/Cancel không kèm phím bổ trợ khi đúng popup của nút Layout hiện tại đang mở, nút đang hoạt động và không có hộp thoại, xác nhận hay bảng lệnh giữ quyền xử lý. Nút đã được đăng ký trong lượt vẽ hiện tại trước khi Craft trả focus; không lưu ID để chuyển focus ở lượt sau. Không đổi menu View → Layout, lệnh, kích thước menu, màu sắc, pane, phím tắt, dependency hay dữ liệu đã lưu.

## Kiểm chứng

- Trước khi sửa: menu đóng **36/36**, nhưng cả AccessKit, egui và Craft đều không trả focus về Layout (**0/36**). Nút More vẫn nhận đủ ba tín hiệu **36/36**. Sau sửa, Layout nhận đủ cả ba **36/36**. Mỗi ca đưa focus vào một hàng thuộc đúng popup trước khi nhấn Escape.
- 900×600, 1024×768, 1366×768; tỷ lệ 100/125/150%; Anh/Việt; sáng/tối. Mỗi ca mở Layout bằng chuột, sau đó mở trong chế độ tập trung bằng Enter trên nút đã có focus hoặc qua AccessKit (mỗi cách 18 ca), rồi nhấn hai lần Escape riêng biệt.
- Hai kích cỡ đại diện kiểm tra nhấp ra ngoài, chọn Chỉ trình soạn thảo và Chia đôi, đóng lại bằng nút mở, resize qua ngưỡng thu gọn và Escape trong bảng lệnh. Test riêng ở tầng xử lý phím dùng thanh trên thật để xác nhận Escape vẫn còn cho hộp thoại hoặc bước xác nhận, không coi đó là bằng chứng đã vẽ/đóng hộp thoại. Ngoài ra có hai ca thực thi hộp thoại Phím tắt trong workspace đầy đủ; một ca rộng mô phỏng thanh tiêu đề hệ thống, không mở cửa sổ hệ điều hành.
- Hình chữ nhật của 36 popup và 324 bản ghi loại/nhãn/vùng tương tác khớp R0 lẫn lần tái hiện lỗi. Không thay đổi file nguồn, buffer, revision, con trỏ/vùng chọn, PDF hiện tại hay nội dung khôi phục. Chỉ dùng project tạm trong sandbox offline, không đọc project người dùng, gọi trình biên dịch, mở cửa sổ thật, dùng GPU hay cập nhật ảnh chuẩn.
- Hồi quy giao diện chính, điều hướng M2, Escape của hộp thoại, ma trận PDF nhiều cỡ, chính sách tĩnh, fmt/i18n và Clippy cho toàn workspace: xem [manifest](VUX6-LAYOUT-FOCUS.manifest.json) để đối chiếu mã nguồn và log. Bộ kiểm tra tích hợp, CI và nghiệm thu native/trợ năng thật được theo dõi riêng.

Trong lúc thử guard, Word Count gặp lại lỗi trùng ID ở chế độ debug đã được theo dõi riêng. Hộp thoại Giới thiệu cũng gặp cảnh báo trùng ID trong lúc Craft đo nhãn. Không tính hai lần này là đạt và không tắt cảnh báo. Mật độ menu Layout và bản dịch nhãn thanh chia pane nằm ngoài phạm vi. Có thể hoàn tác R1 mà không phải chuyển đổi dữ liệu.
