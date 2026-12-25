# VUX-5 Settings — R1 vừa khít ở compact

[English](VUX5-SETTINGS-FIT.en.md) · [R0 đã đo](VUX5-SETTINGS-R0.vi.md) · [Manifest R0 lịch sử](VUX5-SETTINGS-R0.manifest.json)

**Đã chuẩn bị ứng viên sửa hẹp; chưa chạy test, so sánh, gate tích hợp hoặc CI.** R0 đã đo trên host hộp thoại thật, với 168 control cột phải và 72 rect Save bị cắt trên 12 cấu hình 900×600; ở sáu cấu hình Compiler tiếng Việt, ba công tắc và Save không có giao phần hiển thị. Test và bằng chứng R0 vẫn là lịch sử; không sửa PNG hoặc manifest cũ.

Chỉ đổi tỉ lệ trần chiều rộng ContentCapped của overlay Settings hiện hữu từ mặc định 0,8 sang 0,9 riêng (trần 810pt ở 900pt). Tỉ lệ chiều cao vẫn 0,9; giữ fit nội dung tự nhiên, style, padding, layout, handler và các hộp thoại khác. Chiều rộng tối đa đo được ở wide là 806,625pt. Phải xác minh ứng viên trên app thật; không đổi dialog toàn cục, theme, pane, engine, preferences, nguồn, keychain hay persistence.

Các kiểm tra cần hoàn thành với quy trình giả lập cách ly tương tự:
- Wrapper R1 nghiêm ngặt riêng gọi đúng child ignored của nó với fixture giả lập R0, không phải đường mở Settings live. Lặp 168 quan sát geometry, 16 biến thể và 8 luồng bản nháp; giữ nguyên wrapper quan sát R0 và bằng chứng lịch sử. Dự kiến thêm khoảng 28 giây cho test nghiêm ngặt trên cùng máy/tải; thêm một test bình thường và một child ignored nội bộ.
- Yêu cầu geometry tương tác dialog/control/footer/nav đầy đủ ở cả 28 cấu hình, và chữ paint quan sát thật nằm hoàn toàn trong clip thật. Đo riêng mặt track/thumb công tắc, mũi tên sau/mặt select thật và mặt footer/trường nhập paint thật. Giữ caption nav Reference tiếng Việt rút gọn có chủ ý, không dùng để che lỗi cắt nội dung. Control bật giữ hit bounds và quyền tương tác pointer thật; ý nghĩa disabled, tab đã chọn và bất biến nguồn/trạng thái riêng giữ chính xác.
- Các thao tác pointer Stop-on-error compact VI từng không tiếp cận được phải nhận pointer thật đầy đủ, không dùng AT recovery vì không có hit của R0 trong luồng nghiêm ngặt. Không kích hoạt Save, key, build thật, reference hoặc provider. Giữ 2 Cancel thật, 2 Close thật và 4 lần Escape đầu tiên đóng hộp thoại, bản nháp giả lập bị bỏ ngay và live/preferences/nguồn/recovery/PDF không đổi.
- Dùng lại 40 ID ảnh giả lập giống nhau trong thư mục ignored riêng mới; so sánh clip, paint, raster trước/sau thật và geometry 1024/wide đã chuẩn hóa với quan sát lịch sử. Không cập nhật golden. Ghi khác biệt đo được chính xác, không tuyên bố layout giống hệt hoặc nghiệm thu native khi chưa đo.
