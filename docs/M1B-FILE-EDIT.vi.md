# M1b-1 — Menu File và Edit gọn hơn (R1, candidate)

[English](M1B-FILE-EDIT.en.md) · [Bằng chứng trước sửa](VUX0B-ROOT-MENU.vi.md) · [Kiểm kê lệnh](OVERLEAF-MENU-LEDGER.vi.md)

Giữ nguyên thứ tự sáu menu chính. Chỉ nhóm lại File/Edit; Dashboard, View, Insert, Format, Help, Layout/title, toolbar editor và PDF không đổi. Giữ đủ 23 lệnh File (22 trên Windows) và 15 lệnh Edit, thao tác phổ biến trực tiếp và đúng một cấp menu con. Không thêm ID palette hay phím tắt. Giữ nguyên nhãn lệnh, điều kiện bật/tắt, handler và xác nhận/picker, thời điểm áp dụng tùy chọn.

| Menu | Trực tiếp | Menu con |
| --- | --- | --- |
| File | Khôi phục thay đổi, Tạo tệp ở gốc, Lưu, Lưu tất cả, Đếm từ, retex thử nghiệm ngoài Windows, Dashboard, Thoát | **Dự án mới:** LaTeX, Typst, từ mẫu. **Mở:** dự án, tệp, mẫu. **Nhập:** ZIP dự án, tệp. **Xuất:** PDF, ZIP nguồn. **Tệp trên ổ đĩa:** so sánh, nạp lại tệp sạch. **Công cụ dự án:** History, quản lý phiên bản, kiểm tra nộp bài. |
| Edit | Undo/Redo, Chọn tất cả, Toggle comment, Tìm, Kiểm tra chính tả, Thư viện tham khảo local, AI sửa nhiều tệp | **Tìm kiếm:** Tìm/thay thế, thay trong tệp đang mở, tìm trong dự án, tìm PDF. **Tùy chọn:** Autosave, Settings, AI settings. |

Đo độ rộng nhãn/phím tắt đã dịch, tái sử dụng hàng menu và cuộn dọc có giới hạn, dùng ngăn xếp parent/submenu của egui thay vì popup độc lập. Chỉ điều hướng không chạy lệnh. Không đổi quyền hay quy trình xử lý source/disk/recovery/registry/build/picker/network; lệnh tường minh vẫn qua guard cũ. Giữ đúng đối tượng file active, điều kiện reload sạch, xác nhận khi thoát, retex không lưu lâu dài và guard PDF cũ.

## Nghiệm thu (chưa chạy)

Giữ nguyên manifest lịch sử 24/12. Chạy lại ma trận sáu menu EN/VI sáng/tối compact/wide 900/1024/1920; kiểm kê đầy đủ đường dẫn/điều kiện bật tắt của tám menu con, hover chuột thật, vùng tương tác và giới hạn viewport, đủ chỗ vẽ nhãn/phím tắt/mũi tên kể cả 900×480, không lặp lệnh ở root; Left/Escape về category khi chuột đứng yên, Right mở lại, Escape về root, giữ source/fixture/PDF. Giữ test New file/Cancel và Quit tail bằng chuột/bàn phím, ép viewport synthetic thấp hơn để vẫn kiểm tra cuộn thật nếu cần. Chạy lại các guard M1a qua đường dẫn đã chuyển và PDF Find qua Edit → Search. Thêm ca New LaTeX project bằng chuột/Cancel và Replace in open files bằng AccessKit/Cancel. Kiểm tra 22 ID/phím tắt cũ, gate đầy đủ và CI đúng commit. Chụp ảnh synthetic đối chiếu, không đổi golden. Nghiệm thu WM/IME/AT native tách riêng.
