# VUX-5 Settings R0 — baseline hộp thoại với dữ liệu giả lập

Trạng thái: **đã chuẩn bị baseline chỉ gồm test; chưa chạy và đo**. Chưa triển khai thay đổi Settings hoặc đóng checklist nghiệm thu VUX-5.

## Phạm vi

Harness hiển thị hộp thoại Settings thật của ứng dụng trong dự án LaTeX hoặc Typst giả lập dùng một lần, LineEditor và PDF tự tạo. Preferences được đưa vào ứng dụng dưới dạng bản nháp giả lập xây dựng tường minh (kể cả provider/model/URL/trạng thái key AI và tên từ điển hư cấu). Đây **không** phải test đường mở Settings thực tế: đường đó có thể đọc key môi trường và keychain hệ thống ngay cả khi không ở tab AI. Không gọi đường đó. Sau bước thiết lập, các tab, control, sự kiện bàn phím/accessibility, cuộn và đường đóng của hộp thoại thật được chạy.

Không Save, Remember/Forget key, Send, mở/chọn thư viện tài liệu tham khảo, compiler thật, dự án người dùng thật, mạng hoặc lưu thiết lập thật. Bản nháp chỉ được đổi trong host. Test so sánh thiết lập đang dùng của app, nguồn/revision/dirty, byte file recovery và UI settings/registry riêng của test, trạng thái build và PDF đã chấp nhận trước/sau tương tác. Chỉ quan sát, không kích hoạt action thư viện tham khảo và action key AI. Không đổi production, golden, dependency, token màu hoặc pane.

Test control bình thường gọi đúng một child test ignored trong cùng binary, với temp/home/XDG riêng mới và môi trường được lọc. Child sở hữu đường dẫn settings test riêng theo PID và chạy cả ba nhóm, tránh tranh chấp với test CI chạy song song khác. Đường raster opt-in vẫn riêng.

## Bằng chứng dự kiến

- 168 quan sát trang: sáu tab Settings trên 28 cấu hình EN/VI, sáng/tối, 900x600 và 1024x768 @ 100/125/150%, thêm 1920x1080 @ 100%. Ghi AT giữ lại tách biệt với widget bounds đã đăng ký, bằng chứng clip/hit, focus và chữ thực sự được paint trùng khớp. Ghi thao tác cuộn AI chỉ qua sự kiện wheel thật.
- 16 quan sát biến thể compact: thiếu từ điển, AI không khả dụng, Typst và lựa chọn LaTeX không hỗ trợ draft. Kiểm tra trạng thái disabled/enabled trên control thật.
- 8 luồng control thật: pointer/AT/bàn phím chuyển tab và đổi bản nháp, đóng bằng Cancel/close-overlay/Escape, bất biến nguồn/thiết lập đang dùng và mở lại từ bản giả lập tường minh. Ghi focus bàn phím và kết quả đường tương tác thật; thiếu geometry/paint/route không được tính là test pointer thành công.
- 40 ảnh Vulkan thật chạy opt-in, trong thư mục target riêng được ignore: 24 trang compact cơ bản, 4 trang compiler Typst, 8 quan sát compact biến thể/sau thử cuộn, 2 AI wide và 2 AI có scale. Không cập nhật snapshot.
- Đường mở native/thao tác keychain/provider thật, thiết bị hỗ trợ accessibility và nghiệm thu native ba hệ điều hành vẫn riêng biệt, chưa xác minh.
