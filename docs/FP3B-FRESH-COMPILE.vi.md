# FP3b — trình biên dịch ngoài: staging mới, không quét xóa bên cạnh (R2)

## Phạm vi

Luồng LaTeX/Typst dùng trình biên dịch ngoài vốn đã tạo TempDir `.pho-typeset-build-*` mới cho mỗi lượt. Luồng này chưa có cache tệp sinh ra tái sử dụng được xác minh để xóa. Tiền tố tên, quy tắc cũ hơn 24 giờ và marker có thể ghi không chứng minh quyền sở hữu tất cả tệp trong một thư mục cũ. Bỏ việc quét xóa và marker không còn cần thiết; giữ nguyên thư mục cũ hay của người khác. Chỉ TempDir của chính lượt chạy này tham gia cơ chế dọn hiện có khi kết thúc bình thường. Tiến trình bị ngắt có thể để lại tệp; đây là chủ động giữ dữ liệu, không phải thông báo đã xóa cache thành công.

Settings → Compiler hiển thị thông tin thụ động EN/VI. Dùng luồng Compile/Stop hiện có khi muốn biên dịch; mở Settings không chạy build, không xác nhận trust, không xem trước hay xóa gì. Không thêm thao tác, lệnh shell, auto build, dependency, quyền hoặc đổi cơ chế công bố kết quả. Giữ chính sách PDF/SyncTeX tốt gần nhất; log vẫn theo luồng build cũ, kể cả lỗi/hủy. Snapshot preamble của retex thử nghiệm và cache của compiler bên thứ ba nằm ngoài phạm vi.

## Kiểm tra rủi ro

1. **Đầu vào không tin cậy:** tên thư mục output có sẵn, marker (kể cả symlink), thời điểm sửa đổi, nội dung thư mục và lượt build khác đang chạy. Chúng không cấp quyền xóa.
2. **Thoát phạm vi:** không liệt kê thư mục bên cạnh hoặc xóa đệ quy dựa trên những đầu vào này. Giữ kiểm tra tiến trình và đường dẫn output hiện có; không thêm thao tác xóa tổng quát và không khẳng định đã xử lý mọi trường hợp trình biên dịch ngoài được tin cậy tự thay đường dẫn TempDir *đang chạy*.
3. **Mất/lộ dữ liệu:** giữ source, dữ liệu người dùng, fixture riêng tư/recovery, staging khác, PDF/SyncTeX tốt gần nhất; không thêm telemetry hay mạng. Staging còn lại sau crash có thể tích lũy; thông báo trung thực thay vì đoán quyền sở hữu. Không thêm nút dọn khi chưa duyệt thiết kế xác minh tệp thuộc ứng dụng.
4. **Bằng chứng:** chạy đúng luồng build ngoài với latexmk/Typst giả lập trong thư mục tạm biệt lập: marker giả đã cũ, marker symlink, thư mục trùng tiền tố không marker, thư mục mới, tệp lồng nhau, tệp thường và thư mục liên kết; nhiều build mới chỉ dọn staging của lượt chạy; staging đang hoạt động có mtime cũ vẫn tồn tại khi build khác chạy; hủy và output lỗi giữ PDF/SyncTeX tốt gần nhất tương ứng. Kiểm kê bố cục Settings thật để xác minh thông tin thụ động trong hai ngôn ngữ. Fixture không dùng thư mục người dùng hay toolchain ngoài thực tế.

R2: cần review độc lập, full gate gồm cargo-deny, CI, duyệt CODEOWNERS của người phụ trách và ghi riêng QA native. Hoàn tác ưu tiên vẫn bỏ quét xóa: có thể revert thông tin UI/tài liệu riêng nếu cần, không khôi phục việc xóa tự động thiếu xác minh. Cache có quyền sở hữu, xem trước xóa hay dọn dữ liệu trong tương lai cần thiết kế R2 và duyệt riêng.
