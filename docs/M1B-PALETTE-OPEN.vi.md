# M1b — Click mở bảng lệnh (R1)

[English](M1B-PALETTE-OPEN.en.md) ·
[Baseline menu gốc](VUX0B-ROOT-MENU.vi.md) · [Bảng đối chiếu lối vào M0](OVERLEAF-MENU-LEDGER.vi.md)

Baseline lịch sử VUX-0b2b quan sát View → Command palette bằng click
con trỏ thật không giữ bảng lệnh mở ở 32/32 ca; kích hoạt AccessKit
thật riêng và Escape pass 32/32. Handler menu mở bảng lệnh sớm hơn
kiểm tra đóng khi click ngoài của bảng lệnh trong cùng frame.
Giữ nguyên kết quả lịch sử và manifest đó.

**Phạm vi R1:** lần hiển thị thật đầu của bảng lệnh mới mở ghi số
frame cộng dồn egui. Chỉ bỏ qua đóng khi click con trỏ ngoài trong
frame mở đó, kể cả các pass layout lặp; frame tiếp theo trở lại hành
vi click ngoài cũ. Mở lại reset mốc. Không đổi Escape, xử lý chọn
hàng, thiết lập/khôi phục focus, phím tắt, danh mục lệnh và điều kiện
bật. Không nhóm lại menu, thêm lối vào/ID lệnh, hành động sửa nguồn,
lưu trạng thái, dependency, quyền hay network.

**Đề xuất regression (chưa chạy):** tăng cường ma trận lịch sử cho
lối View qua con trỏ thật và AT riêng: trường bảng lệnh có tên,
bật và focus thật phải còn mở, rồi Escape. Thêm một ma trận ca
compact/wide EN/VI thật (900×600 @125% EN sáng, @150% VI tối;
1920×1080 @100% EN tối/VI sáng): mở con trỏ và Escape; mở lại bằng
con trỏ rồi click riêng vào điểm status bar không tương tác ngoài
bảng lệnh thật và các vùng input đã cắt hiện hành; Ctrl/⌘ K cũ rồi
Escape khôi phục focus menu gốc trước đó; click AT riêng rồi Escape.
Kiểm tra tập file và byte tổng hợp, nội dung nguồn mở/dirty/revision,
identity/generation PDF Unverified đã nhận, locale/theme và build
trust không đổi. Không nhấn Enter, gọi Compile, mở picker, chọn lệnh
hay dùng dự án thật. Test guard/danh mục và đuôi File cũ giữ nguyên.
Gate local/full, review độc lập và nghiệm thu native tách riêng.
