# FP4a-1 — sửa ô bảng theo ngữ cảnh Visual (R2)

Sau FP4a-0, mỗi fold bảng LaTeX đang hiển thị đủ điều kiện có một nút gọn
**Sửa ô trong bảng**. Giữ Code/Visual, các pane bo góc tách biệt, modal Table
cells toàn cục và lệnh raw hiện có. Không thêm lệnh/MCP/JSON công khai,
dependency, provider, mạng, quyền, tự ghi source hoặc compile.

- Chỉ hỗ trợ `tabular` không dấu sao trên dòng riêng, bảng chữ nhật 1–8 hàng ×
  1–8 cột, spec l/c/r và vạch dọc đơn giản, các vùng byte UTF-8 duy nhất do
  scanner cấp và đường kẻ ngoài được kiểm chứng. Header không hỗ trợ,
  bảng gộp/lồng/lệch/dấu sao hoặc ngữ cảnh literal, comment, toán, đối số,
  lệnh/môi trường không rõ thì sửa trong Code.
- Bộ kiểm tra lexical nội bộ engine dùng lexer/scanner cũ, giới hạn nguồn
  256 KiB, 2.048 backslash, 256 dấu mở/đóng môi trường, dòng đối số 4 KiB.
  Chỉ ngữ cảnh trực tiếp ở fragment hoặc thân document, có thể nằm trong float
  table thường. Danh sách lệnh và đối số bảo thủ có thể ẩn nút với tài liệu
  phức tạp; chỉ nhận \verb đóng đủ với dấu phân cách không phải chữ/khoảng trắng
  và verbatim/verbatim* thường, đúng dòng riêng, không tùy chọn. Listing của
  package/ngữ cảnh toán không rõ bị từ chối. Không phải bộ đánh giá macro/sandbox TeX.
- Đối chiếu đúng byte nguồn thô của fold với một vùng engine, không dò chuỗi
  hiển thị, thứ tự bảng hoặc ô đã render. ID theo tệp, epoch chọn, revision,
  digest và thế hệ selection. Click thân bảng giữ hành vi cũ; render chỉ
  kiểm tra thuần lexical, cache theo scan Visual, không đọc file.
- Modal Table cells hiện có giới hạn đúng một bảng, chỉ SetCell và Undo
  chuyên biệt. Kiểm tra trước phép thay thế SetCell thực tế vẫn giữ bảng
  hợp lệ rồi mới gọi Apply có stamp/receipt FP4a-0. Mở lại đúng phạm vi mới,
  giữ phạm vi trước/sau trong receipt Undo. Không fallback sang bảng khác.
  Giữ kiểm tra nguồn/đĩa, byte/dirty khi Undo, recovery và chờ Lưu chủ động;
  no-op/cancel/thao tác cũ/không hỗ trợ không làm thay đổi dữ liệu.
- QA: hai bảng render giống nhau nhưng byte khác nhau sau Unicode, pointer,
  AccessKit và focus, EN/VI × hẹp/rộng × sáng/tối; sửa đúng một transaction
  bộ đệm, Undo, không tự ghi nguồn/PDF. Kiểm tra selection/epoch/revision/
  thay tệp đĩa cũ, không có nút trên fold không hỗ trợ, Code hoặc Typst.
  Test headless tổng hợp không phải nghiệm thu native/IME/trình đọc màn hình.

Rollback bằng revert toàn PR, giữ FP4a-0; không xóa draft recovery hoặc thay
source người dùng đã Lưu chủ động.
