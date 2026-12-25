# Đếm từ: sửa lỗi đo hộp thoại trong chế độ kiểm tra nghiêm ngặt (R1)

[English](WORD-COUNT-R1.en.md) · [Bằng chứng và mã băm](WORD-COUNT-R1.manifest.json) · [Mốc M2 trước khi sửa](M2-ROUTE-QA.vi.md)

**Thay đổi.** Trong một lượt bố trí, Craft có thể đo cùng hộp thoại ở nhiều chiều rộng. Lưới Đếm từ dùng lại ID cho các ô có vị trí khác nhau. Chế độ debug phát hiện trùng ID rồi thất bại khi vẽ biểu tượng ngọn lửa của cảnh báo. Nay chỉ bản sao dùng để đo lưới Đếm từ nhận số thứ tự riêng cho từng lần đo. Số thứ tự bắt đầu lại mỗi lần hiển thị; lưới thật, hộp thoại khác, phông chữ, cảnh báo, cách tính số liệu và dữ liệu người dùng không đổi.

**Trước và sau.** Cùng một phép thử nghiêm ngặt: trên `3985579`, cả bốn tiến trình con đều thất bại (Cargo trả 101). Trên `2c6cc05`, cả bốn đều đạt; mỗi ca mở, đóng bằng Esc rồi mở lại đúng đường cũ. Tài liệu và manifest M2 cũ vẫn ghi nhận kết quả lịch sử, không bị sửa lại.

| Cửa sổ (100%) | Ngôn ngữ/giao diện | Đường mở |
|---|---|---|
| 900×600 | EN/sáng | Lệnh JSON `document.stats` qua kiểm tra điều kiện |
| 900×600 | VI/tối | Menu Tệp, Enter khi mục được chọn |
| 1366×768 | EN/tối | Chọn trong bảng lệnh rồi Enter |
| 1366×768 | VI/sáng | Nhấp mục trong menu Tệp |

Bản sao dự án mẫu có kết quả kỳ vọng độc lập: **64 từ, 3 tiêu đề, 0 toán trong dòng, 0 toán khối, 626 ký tự (tệp LF), 556 ký tự không tính khoảng trắng, 19 dòng có nội dung**. Cả 56 cặp nhãn/giá trị đúng hàng, đúng ngôn ngữ, chữ được vẽ đủ. ID của ô thật không đổi khi mở lại. Trong cả 8 lần mở, hộp thoại chặn ba phím tắt Tìm/Bảng lệnh/Tìm trong dự án; Esc đóng được. Không có lệnh đầu ra nền tảng trong 744 bước kiểm tra. Tệp dự án, bộ đệm, phiên bản, cờ chưa lưu, PDF và dữ liệu riêng về khôi phục/lịch sử/cài đặt đều giữ nguyên.

**Chạy lại trong môi trường offline cô lập.** Lệnh đầu chạy bốn ca Đếm từ bắt buộc phải đạt, mỗi ca có tiến trình, ngữ cảnh và bản sao mẫu riêng. Lệnh sau chạy phần còn lại của bộ M2 cũ. Lỗi cũ không còn được tính là thành công.

```sh
cargo test --locked --offline --workspace -j1 m2_word_count_routes_isolated -- --nocapture
cargo test --locked --offline --workspace -j1 m2_route_verification_isolated
```

Đã qua chính sách UI nguyên bản, định dạng, kiểm tra bản dịch, test M2/hộp thoại/cài đặt/engine liên quan và Clippy nghiêm ngặt cho mọi target. Không mở ứng dụng native, dùng dự án thật, gọi trình biên dịch tài liệu, hộp chọn tệp, keychain, mạng hay GPU. Đây không phải bằng chứng bản release bị sập hoặc nghiệm thu native trên ba hệ điều hành.
