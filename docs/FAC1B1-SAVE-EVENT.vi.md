# FAC1b1 — sự kiện Save đã xác minh, một yêu cầu tự động (R2)

[English](FAC1B1-SAVE-EVENT.en.md) · [Fast Auto Compile](FAST-AUTO-COMPILE.vi.md) · [FAC1a công bố](FAC1A-BUILD-PUBLICATION.vi.md) · [Secure SDLC](SECURE-SDLC.vi.md)

## Phạm vi

Thao tác Save/Save All/autosave đường dẫn native đã kiểm tra hiện có trả số file thực sự ghi thành công cho GUI trong cùng tiến trình. Chỉ lượt ghi dương đã hoàn tất kiểm tra (gồm checkpoint recovery hiện có) được phát thông báo dùng một lần. No-op, lỗi/một phần và Save reference không phát thông báo tự động; giữ nguyên lỗi trả về, history/recovery, giữ chờ Save thủ công và kiểu trả về Save Rust thông thường/JSON công khai.

Receipt là object live không tái sử dụng, opaque, gắn nguồn Autosave hoặc Explicit thực tế, lần mở dự án, root/main và revision sau Save. Chỉ receipt hiện tại đúng danh tính được tiêu thụ; token cũ không thu hồi token mới. Invalidation nguồn/session, thao tác Save thực tế khác hoặc thu hồi quyền build sẽ bỏ receipt chưa dùng. Tiêu thụ trước lập plan build, lấy mẫu F01, hủy hay dispatch, kể cả luồng bị chặn. Các lượt Save dương khác nhau vẫn độc lập dù byte hay mẫu F01 giống nhau (kể cả mẫu không có).

Luồng phát sinh từ Save kiểm tra tùy chọn tự động hiện có, lifecycle, các loại trừ chờ Save chính xác, A5 dirty/batch đang giữ, reference/cleanup và trạng thái recovery/review đang chờ. Bản nháp recovery chưa mở do chọn Later không cản autosave thường của file khác, nhưng lượt Save đó không kích Compile tự động khi recovery còn chờ. Nếu Save source review đã kiểm tra thành công mà metadata còn chờ hoàn tất, không tự Compile. Preview hold sạch ở file không phải main không cản build tự động đã cấu hình cho edit thường không liên quan. Autosave giữ debounce edit 1,5 giây và chốt trust/buffer sạch hiện có. Save rõ ràng giữ luồng xác nhận dirty/Trust/retex khi đủ điều kiện khác, và Compile thủ công/đã xác nhận luôn là hành động mới theo kiểm tra hiện có; không thêm debounce, backend, retry, lưu ngầm hoặc đổi trust.

## Threat check

1. **Input:** kết quả Save đã xác minh, thông báo cũ/lặp, lần mở/revision, recovery/edit đang giữ, hoàn tất reference và review.
2. **Biên:** receipt Rust dùng nội bộ từ lượt ghi thực sự thành công, đúng danh tính live và tiêu thụ một lần; không lệnh/JSON/MCP mới, nội dung tùy ý hay quyền ghi mới.
3. **Mất/rò dữ liệu:** không vô tình hủy/khởi động lại build, nâng bằng chứng fingerprint cũ, công bố source đang giữ, dispatch sau Save một phần hay coi lỗi hoàn tất metadata là thẩm quyền tự động. Giữ xác nhận người dùng và Compile thủ công hiện có.
4. **Bằng chứng:** luồng Save/Auto/thủ công synthetic kiểm tra thực sự, ghi một phần/xung đột, recovery Later thật, Save cùng byte khác lượt, sự kiện cũ/lặp, mở lại dự án và owner/Stop giả hiện có; fake ở đúng biên lệnh GUI đã kiểm tra (không compiler/provider thật).

## Bằng chứng và giới hạn

Baseline chỉ chẩn đoán `06022b7f7d559b20c81a610186b485116ace103b` trên main đã merge FAC1a thực tế `8d1eec518a4501d6b49909e2bdb9dbd793c2d76a`: chạy 6, đạt 5, lỗi đúng dự kiến 1, raw101, không thấy lookup/invocation Toolchain bị cấm. Oracle đỏ duy nhất là **lần thử vào build() ở biên sớm** (1 thay vì 0) sau autosave file khác đã kiểm tra và bản nháp recovery vẫn giữ do Later. Năm ca dương chứng minh debounce/no-op hiện có, lượt ghi thật cùng byte khác lượt, từ chối Save All một phần và xác nhận thủ công/tương tác. Không phải bằng chứng dispatch backend thật, thông báo runtime lặp, tăng tốc compiler, nghiệm thu native hay output đầy đủ đúng.

Bản sửa cần kiểm thử tập trung đúng head, strict/full security gate, reviewer độc lập và CI chính thức. Danh tính receipt chỉ loại trùng chính thông báo Save đó; không chứng minh nguồn/phụ thuộc hoặc worker đang chạy đã đọc dự án đã lưu bất biến. FAC1b2 quyền thế hệ ghi nguồn đã biết (kể cả thay đổi khi chưa có yêu cầu mới), FAC1b3 bằng chứng F01 theo yêu cầu, FAC2–5 và benchmark 100/200/300 trang/nghiệm thu native là phần riêng. Không thêm dependency, quyền, backend hoặc mạng.
