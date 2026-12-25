# VUX-4 History R1 — Escape khi đang sửa label

[English](VUX4-HISTORY-ESCAPE.en.md) · [R0 đã đo](VUX4-HISTORY.vi.md) · [Manifest R0 giữ nguyên](VUX4-HISTORY.manifest.json)

**Trạng thái:** candidate triển khai và test hồi quy phạm vi hẹp; còn chờ chạy thật, reviewer độc lập, full gate tích hợp và CI. R0 quan sát 0/8 ca hủy Add label bằng Escape lần một/lần hai khi text field thật đang focus; click Cancel đạt 8/8. Manifest R0 vẫn là bằng chứng lịch sử, không phải kết quả sau sửa.

History đã có ưu tiên modal, rồi hủy draft label active, rồi Back. Cancel được route tới Craft text field đang focus không tới helper cấp cửa sổ. Đọc report Escape đã route của runtime hiện có **chỉ khi đang edit label History và không có modal sở hữu Escape**. Hủy draft label chưa lưu, giữ màn hình và selection, trả focus cho nút mở Add/Rename thật đang enabled của cùng snapshot được chọn sau khi nút được đăng ký, giữ route Back cũ cho lần Escape riêng tiếp theo. Không đổi route Escape khác, công việc label/restore/storage/checkpoint, quyền, policy, source, layout, bảng màu hoặc golden.

Test hồi quy synthetic thật mới gồm 24 luồng: tám ca EN/VI sáng/tối compact/wide, mỗi ca Add label bằng chuột, Rename bằng AT, xác nhận Restore modal phía trên draft Add chưa lưu. Gõ draft thật, xác minh modal sở hữu Escape mà không chấp thuận Restore, Escape thứ nhất khi sửa label chỉ đóng field và trả keyboard/AT focus về nút mở hiện tại, Escape riêng tiếp theo quay về editor. Phải giữ nguyên source tổng hợp, dirty buffer, caret, revision, đĩa, nội dung/metadata snapshot và định danh PDF. Giữ regression R0 geometry, pointer Cancel, compare/filter/Current, missing-side và titlebar. QA native WM, IME, trợ năng thiết bị và package tách riêng.
