# FP5a — trạng thái trống của Bibliography đúng nghĩa (R1)

[English](FP5A-REFERENCE-LABELS.en.md) · [Roadmap tính năng](OVERLEAF-FEATURE-ROADMAP.vi.md)

Nút trong panel Bibliography khi trống ghi `.bib` nhưng thực tế mở bộ chọn tệp
RIS/CSL-JSON, còn hướng dẫn nhầm DOI nằm trong menu Tệp. Dự án đã có tài liệu
tham khảo nhưng lọc không khớp mục nào cũng hiển thị cùng thông báo trống.
Phạm vi này chỉ sửa ba nội dung đó:

- Chưa có mục: **Chưa có mục tài liệu tham khảo**. Tệp `.bib` thực tế nhập qua
  Tệp → Nhập → Nhập tệp; DOI nằm ở Chèn → Tham chiếu.
- Đã có mục nhưng tìm kiếm không khớp: thông báo không có kết quả thư mục,
  hướng dẫn thử từ khóa khác hoặc xóa nội dung tìm kiếm.
- Nút **Nhập RIS/CSL-JSON…** hiện có vẫn xuất hiện trong cả hai trạng thái,
  giữ đúng bộ chọn tệp, hàm xử lý và điều kiện bật/tắt cũ. Không thêm đường vào mới.

Thư viện tài liệu tham khảo cục bộ và Tìm tài liệu tham khảo giữ nguyên đường
vào và hộp thoại hiện có. Mở hộp thoại không đồng nghĩa nhập dữ liệu hay gửi yêu
cầu tới nhà cung cấp. Giữ nguyên menu Chèn, điều kiện LaTeX/Typst, 22 ID lệnh
palette/JSON, bố cục sidebar và mọi thao tác khác.

Không thêm quyền ghi nguồn, sửa metadata, phụ thuộc, nhà cung cấp, yêu cầu mạng,
thiết lập hay tự động nhập/Lưu/Biên dịch. Luồng thêm DOI/Zotero/tìm tài liệu/RIS
cũ **chưa** được tăng cường an toàn trong PR này: đổi phạm vi và hủy yêu cầu,
xác thực đích, chèn và lưu thủ công cần R2 riêng được duyệt. Git và Review cũng
nằm ngoài phạm vi.

Test hồi quy dùng workspace Code thật ở 900×600, EN/VI, sáng/tối, cả khi chưa có
mục và khi đã có mục nhưng lọc không khớp. Tương tác AccessKit thật với rail,
ô tìm kiếm, nút, và Escape mở/hủy các hộp thoại thư viện cục bộ/tìm tài liệu.
Không kích hoạt bộ chọn tệp native hay nút gửi yêu cầu. Kiểm tra nhãn/hướng dẫn,
giữ nguyên buffer/revision, thiết lập, recovery, đường dẫn và byte trong fixture
dự án/trạng thái riêng, không sinh job nhà cung cấp/build. Test UI tổng hợp
không chứng nhận AT/IME, compositor hay bộ chọn tệp native thực tế.

Kết quả thực tế trên commit nguồn/test `adbc171d2d00183ff1d3e8fd3969f2c55be87708`:
1/1 test qua, 8/8 ca, 16/16 lần mở hộp thoại và đóng bằng từng lần bấm/thả Escape
độc lập. Mỗi ca kiểm tra CTA bật, tên truy cập đầy đủ và khung nằm trong viewport;
không khẳng định kết quả raster/font hay AT native. Test chạy offline trong home
riêng, không mạng/GPU, mã thoát 0. SHA-256 của log test:
`cf1cdba0a340aa76a8e8cd9b3b0be75d44e6420457528df18f52048b26def8ab`.
Hai lần thử trước chỉ sửa test: assertion truy cập trường private và chuỗi Escape
không thả phím khi chuyển hộp thoại; mã runtime không đổi. UI ratchet, i18n,
format và diff đã qua; review độc lập, full security gate local và CI vẫn là các
điều kiện merge riêng.

Rollback: revert PR sửa nhãn này; không cần migration hay dọn dữ liệu người dùng.
