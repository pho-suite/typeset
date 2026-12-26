# FP5b — nội dung hộp thoại Git đúng nghĩa (R1)

[English](FP5B-GIT-LABELS.en.md) · [Roadmap tính năng](OVERLEAF-FEATURE-ROADMAP.vi.md)

Hộp thoại Git không nên ghi tạo kho không thay đổi tệp nào, hoặc PHO Typeset
không push trong khi đã có thao tác Push riêng. Menu Tệp → Công cụ dự án →
Quản lý phiên bản… vẫn mở cùng hộp thoại **Quản lý phiên bản Git**. Nội dung
mới nói rõ tạo kho khởi tạo dữ liệu `.git` cục bộ, Commit ghi các thay đổi đã
stage, còn Fetch, Push và xóa nhánh remote là các thao tác mạng cần xác nhận
riêng. Thông tin dùng thông tin đăng nhập Git của máy vẫn giữ trong phần xác
nhận và xem trước yêu cầu forge hiện có.

Không đổi thao tác, điều kiện bật/tắt, xác nhận, subprocess Git/forge, worker,
phạm vi, quy tắc tin cậy, schema metadata kho, thiết lập dự án, phụ thuộc, menu,
22 ID palette hay đường JSON. Không tự mở/làm mới/tạo kho/stage/commit/fetch/push.
Luồng đọc trạng thái Git hiện có **chưa** được tăng cường bảo mật qua sửa nhãn
này; cấu hình Git/kho bất kỳ, phạm vi đích cũ, giới hạn và an toàn đọc local
cần R2 riêng được duyệt. Không khẳng định đã cô lập helper, hook hay truy cập
mạng gián tiếp do cấu hình Git.

Test hồi quy ở 1920×1080, EN/VI, sáng/tối dùng menu Tệp, submenu Công cụ dự án,
AccessKit mở Quản lý phiên bản và Escape đóng hộp thoại. Tiến trình Unix riêng
chỉ dùng PATH CLI giả và fixture dự án/trạng thái dùng một lần; kiểm trạng thái
Git không khả dụng, chưa có kho và kho mô phỏng có refs local cùng forge khả dụng.
Kiểm nhãn, điều kiện bật/tắt hiện có và chính xác argv/cwd chỉ đọc trạng thái
(gồm kiểm tra version CLI giả); không gọi Git/forge thật, không kích hoạt ghi hay
mạng. Giữ nguyên nguồn, buffer/revision, PDF đang hiển thị, recovery/thiết lập
test và byte fixture. Mở dự án/menu thường và đóng hộp thoại không thêm lần gọi
CLI. Không chứng nhận AT/IME/WM native, Git/remote thật, hay compact/raster.

Kết quả thực tế trên commit nguồn/test `3e84ef61503d7d174d7faa1254b84b30b539d7d3`:
1/1 test ngoài, 3/3 tiến trình con riêng và **12/12** luồng menu→hộp thoại→Escape.
Log CLI giả ghi **84** lần gọi chỉ kiểm tra trạng thái (8 không khả dụng,
12 chưa có kho, 64 kho mô phỏng), đúng argv/cwd, không phát sinh lần gọi khác khi
mở dự án thường, duyệt menu hoặc đóng hộp thoại. Test của candidate đầu bỏ sót
AccessKit value; test sau đọc name hoặc value, mã runtime không đổi. Test chạy
trong home/XDG riêng, không mạng/GPU, mã thoát ngoài 0. SHA-256 log test:
`e4cfa469c99c4391b4c0b7011fda3e88e26d6029c7984e984467866e3de08211`.
UI ratchet, i18n, format và diff đã qua. Review độc lập, full security gate local
và CI là các điều kiện merge riêng.

Rollback: revert PR sửa nội dung; không cần migration hay dọn dữ liệu người dùng.
