# FP4a-0 — ranh giới chỉnh sửa bảng có kiểm chứng (R2)

Phạm vi: chỉ gia cố chức năng Table cells hiện có; tương tác Visual trực tiếp FP4a-1
là PR và review riêng. Giữ Code/Visual, menu, pane bo góc tách biệt, ID lệnh cũ
và chức năng hàng/cột/căn lề/đường kẻ. Không thêm dependency, mạng/provider,
tự ghi source hoặc build, ID MCP/công khai hay bộ phân tích LaTeX thay thế.

## Bốn kiểm tra rủi ro

1. **Phạm vi/cấu trúc.** Bắt buộc đúng ô duy nhất do scanner trả về, byte UTF-8
   bắt đầu/kết thúc, bảng/hàng/cột và nội dung gốc. Từ chối dòng mới, ký tự căn
   cột/comment chưa escape, ngắt hàng, lệnh cấu trúc, ngoặc lỗi và cú pháp không
   hỗ trợ. Quét lại toàn tài liệu để xác nhận số bảng, biên, hình dạng, nội dung
   các ô khác và bảng khác. Bắt buộc header một dòng đầy đủ đã kiểm chứng; chỉ chuyển đổi lệnh kẻ ngoài cùng trên dòng riêng, đồng thời giới hạn kích thước kết quả. Giữ nguyên byte ngoài vùng thay thế. Đây là kiểm tra
   từ vựng, không phải sandbox macro TeX; cú pháp không hỗ trợ sửa ở Code.
2. **Ngữ cảnh cũ/sai.** Modal mang epoch phiên/tài liệu đang chọn, gốc dự án,
   tệp chuẩn đã lập chỉ mục, revision, digest nguồn/đĩa và định danh tệp thường
   đã pin. A→B→A, tài liệu cùng offset, dự án/phiên khác, thay tệp hoặc sửa nguồn
   làm lệnh bị từ chối có thông báo. Lệnh raw cũ chỉ tác động tài liệu *hiện tại*;
   không còn route modal chỉ dùng offset cũ.
3. **Lỗi/Undo/khôi phục.** Kiểm chứng trước khi cập nhật. Cancel, lỗi, no-op giữ
   nguyên byte, dirty, revision và transaction trước. Thay đổi thật là một
   transaction bộ đệm, dùng checkpoint recovery và ngoại lệ autosave hiện có
   để chờ Lưu chủ động; không tự build. Undo kiểm chứng stamp, transaction,
   revision và tệp đĩa, khôi phục đúng byte/dirty trước đó, từ chối nếu đã sửa,
   lưu hoặc đổi tài liệu sau đó. Undo chung không được bỏ qua receipt đã kiểm
   chứng; lệnh raw cũ vẫn dùng Undo chung. Chặn xung đột review/reference/recovery,
   build đang chạy. Chỉ cập nhật neo comment cũ khi có thay đổi thật; không gán
   lại feedback theo phiên bản.
4. **Giới hạn/an toàn.** Chỉ đọc tệp TeX hiện tại đã kiểm chứng/lập chỉ mục,
   qua ranh giới tệp no-follow có giới hạn đọc; giới hạn độ dài ô/tài liệu.
   Không đọc lại chỉ mục nguồn/đĩa không liên quan khi Apply/Undo. Không tài nguyên ngoài, mạng, đánh giá compile hoặc quyền mới. Lưu/Build
   chủ động vẫn theo luồng cũ. Không suy diễn round-trip TeX/Typst chưa hỗ trợ
   hoặc nghiệm thu compositor, IME, AT, Windows/macOS từ test UI tổng hợp.

## Nghiệm thu và rollback

Test engine/modal gồm offset giả, vùng rỗng/một phần, formatting escape Unicode,
payload cấu trúc đơn ô/paste, dữ liệu paste không phải chuỗi, no-op/cancel,
A→B→A, tài liệu cùng offset, phiên khác, tệp đĩa thay đổi, byte và Undo chính xác,
autosave tick không ghi trước Lưu chủ động, route căn lề/đường kẻ và regression
bảng hiện có. Cần gate security đầy đủ, review độc lập và CI trước merge;
nghiệm thu native vẫn tách riêng.

Rollback bằng revert toàn commit (ranh giới engine, stamp, route modal hiện có,
test, i18n). Không migration hay dọn dữ liệu người dùng; không hoàn tác source đã
được người dùng Lưu. Giữ draft recovery và xử lý theo luồng khôi phục/bỏ draft
thông thường, không xóa để rollback ứng dụng. FP4a-1 phụ thuộc ranh giới này.
