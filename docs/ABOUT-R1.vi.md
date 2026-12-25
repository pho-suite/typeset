# Giới thiệu: sửa lỗi đo hộp thoại trong chế độ kiểm tra nghiêm ngặt (R1)

[English](ABOUT-R1.en.md) · [Manifest bằng chứng](ABOUT-R1.manifest.json) · [R1 Đếm từ](WORD-COUNT-R1.vi.md)

Đợt rà soát độc lập trên main `5a5575b` (`c149f36`, chỉ test) tái hiện lỗi trùng ID trong môi trường synthetic debug nghiêm ngặt khi mở Giới thiệu, không cần popup Layout. Nhiều lượt đo cùng một pass của Craft dùng lại ID nhãn egui ở các hình chữ nhật khác nhau; khi vẽ cảnh báo, egui không tìm được glyph ngọn lửa U+1F525. Backtrace xác nhận chuỗi `Context::check_for_id_clash → AppDialog::body → push_id("measuring") → lượt đo Craft`. Đây không phải bằng chứng ứng dụng release/native bị sập.

R1 mở rộng cách cấp số thứ tự riêng cho bản sao dùng đo của Đếm từ, chỉ thêm Giới thiệu. Số thứ tự bắt đầu lại mỗi lần hiển thị hộp thoại. ID thật, salt của Đếm từ, nội dung, màu sắc, phông chữ và mức cảnh báo đều giữ nguyên; hộp thoại khác không thay đổi.

## Kết quả RED / GREEN thực tế

16 ngữ cảnh cô lập tại 900×600 và 1366×768 @100%, EN/VI, sáng/tối, với cả thao tác nhấp chuột và Enter vào mục Giới thiệu thật của menu Trợ giúp. Kiểm thử đối chiếu sáu dòng mô tả, hai nhãn chữ logo, tiêu đề bản địa hóa và phần chữ thực sự được vẽ; ghi nhận ID và vùng hình logo từ cây trợ năng. Không tiêm hộp thoại giả thay thao tác menu.

| Cửa sổ | Ngôn ngữ | Trước (cả hai giao diện/đường mở) | Sau |
|---|---|---:|---:|
| 900×600 | EN | 0/4 | 4/4 |
| 900×600 | VI | 4/4 | 4/4 |
| 1366×768 | EN | 4/4 | 4/4 |
| 1366×768 | VI | 4/4 | 4/4 |

Trên RED mở rộng (`171c8be`), bốn tiến trình con thất bại vì đúng chẩn đoán cũ, 12 tiến trình khác đều mở/đóng hai lượt. Bằng chứng rà soát ban đầu giữ riêng. Trên `e36fb63`, cả 16 ca đều đạt, đủ 32 lượt mở/đóng, 256 nhãn thân và 32 tiêu đề được vẽ đầy đủ. Mười ID thật (hộp thoại, logo, tám nhãn thân) đều ổn định khi mở lại. So sánh 24 lượt vốn đã đạt ở RED: 24/24 có cùng chính xác vùng hộp thoại/logo/nhãn, nội dung văn bản và ID thật. Bằng chứng hình logo là vị trí trợ năng, không phải so sánh ảnh raster.

Cả 96 phím tắt an toàn Tìm/Bảng lệnh/Tìm trong dự án đều bị hộp thoại chặn; Esc đóng được. Trong 2.992 bước đã kiểm tra không phát sinh lệnh đầu ra nền tảng. Tệp dự án, bộ đệm, phiên bản, cờ chưa lưu, PDF, dữ liệu khôi phục/lịch sử/registry/cài đặt riêng đều không đổi. Bốn ca RED thất bại không được bước tiếp vào ngữ cảnh đã panic, dữ liệu vẫn nguyên.

## Chạy lại

Trong môi trường offline cô lập:

    cargo test --locked --offline --workspace -j1 about_audit_routes_isolated -- --nocapture

Bộ test yêu cầu tất cả 16 tiến trình con phải đạt; lỗi panic được truyền lại chứ không tính là thành công. Các test đối chứng Đếm từ, Esc, Layout VUX6 shell, Settings, chính sách UI/i18n/định dạng nguyên bản và Clippy nghiêm ngặt cho mọi target đều đạt. Không dùng dự án thật, trình biên dịch, hộp chọn tệp, keychain, cửa sổ native, mạng hoặc GPU raster. Nghiệm thu release/native/ba hệ điều hành vẫn riêng.
