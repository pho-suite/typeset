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
vi click ngoài cũ. Mở lại reset mốc. Lần test focus đầu còn phát hiện
pass đo kích thước Area có thể mất yêu cầu focus một lần trước khi có
focus stop thật. Giữ yêu cầu đến pass không đo kích thước đầu tiên,
chỉ dùng một lần rồi không giành lại focus. Không đổi Escape, xử lý
chọn hàng, khôi phục focus, phím tắt, danh mục lệnh và điều kiện bật.
Không nhóm lại menu, thêm lối vào/ID lệnh, hành động sửa nguồn, lưu
trạng thái, dependency, quyền hay network.

## Kết quả thực chạy local (25/12/2026)

Source test chính xác `50b9e501e31b04aa2275ec4e4df9a4a529ae6ae4`,
tree `e3977341ccd6865a25a546b9c5397527e8481499` trên main
`796d441` (PR72 baseline menu gốc). Lần đầu trên `00f0af3` build được
nhưng fail tại kiểm tra focus trường bảng lệnh thật; đã sửa giữ yêu cầu
focus qua pass đo kích thước rồi chạy lại. Giữ nguyên manifest baseline
cũ và lỗi đã đo ở đó.

| Kiểm tra | Kết quả thật |
|---|---|
| Ma trận sáu menu gốc cũ | 32/32 ca, 192 inventory menu thật; 32/32 mở View bằng chuột giữ trường có tên, bật và focus rồi Escape đóng; 32/32 kích hoạt AT riêng rồi Escape. Đuôi File hover và New file gốc/Cancel vẫn 32/32 mỗi loại. Hai test Rust pass, một test raster tường minh ignored, 463 UI filtered, 24,46 s. |
| Ma trận compact/wide tập trung | Bốn ca (900×600 @125% EN sáng, @150% VI tối; 1920×1080 @100% EN tối/VI sáng); mở bằng chuột, sự kiện gõ `Text` thật tạo giá trị `palette-focus-probe` trong trường AccessKit, Escape đóng; mở lại rồi click ngoài vật lý tại điểm không tương tác; Ctrl/⌘ K mở rồi Escape trả focus root đã lưu; kích hoạt AT riêng. Một test Rust pass, 465 UI filtered, 1,70 s. |
| Clippy toàn workspace nghiêm ngặt, mọi target | Pass (`--locked --offline -j1 -- -D warnings`, 11,32 s). Phát hiện engine 372, project 37, UI 466 (inventory, không phải số test chạy đầy đủ). |

Harness kiểm tra trường AccessKit thật có tên, bật và focus sau khi mở;
gõ chuỗi thật xác nhận text vào bảng lệnh chứ không vào nguồn, không chỉ
metadata focus. Điểm click ngoài được xác nhận nằm ngoài bảng lệnh và
các vùng tương tác thật; kiểm tra focus egui root đã lưu sau phím tắt và
Escape. Tập file/byte synthetic, nội dung nguồn mở/dirty/revision,
identity/generation PDF Unverified đã nhận, locale/theme và build trust
không đổi. Không nhấn Enter, gọi Compile, mở picker, chọn lệnh, dùng dự
án thật, chụp GPU hay cập nhật golden.

SHA-256 log chạy riêng, xem [bản English](M1B-PALETTE-OPEN.en.md).
Đây là kết quả local headless. Gate đầy đủ đúng commit, CI và nghiệm thu
window manager/IME/AT native tách riêng.
