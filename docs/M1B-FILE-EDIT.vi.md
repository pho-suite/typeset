# M1b-1 — Menu File và Edit gọn hơn (R1, candidate)

[English](M1B-FILE-EDIT.en.md) · [Bằng chứng trước sửa](VUX0B-ROOT-MENU.vi.md) · [Kiểm kê lệnh](OVERLEAF-MENU-LEDGER.vi.md)

Giữ nguyên thứ tự sáu menu chính. Chỉ nhóm lại File/Edit; Dashboard, View, Insert, Format, Help, Layout/title, toolbar editor và PDF không đổi. Giữ đủ 23 lệnh File (22 trên Windows) và 15 lệnh Edit, thao tác phổ biến trực tiếp và đúng một cấp menu con. Không thêm ID palette hay phím tắt. Giữ nguyên nhãn lệnh, điều kiện bật/tắt, handler và xác nhận/picker, thời điểm áp dụng tùy chọn.

| Menu | Trực tiếp | Menu con |
| --- | --- | --- |
| File | Khôi phục thay đổi, Tạo tệp ở gốc, Lưu, Lưu tất cả, Đếm từ, retex thử nghiệm ngoài Windows, Dashboard, Thoát | **Dự án mới:** LaTeX, Typst, từ mẫu. **Mở:** dự án, tệp, mẫu. **Nhập:** ZIP dự án, tệp. **Xuất:** PDF, ZIP nguồn. **Tệp trên ổ đĩa:** so sánh, nạp lại tệp sạch. **Công cụ dự án:** History, quản lý phiên bản, kiểm tra nộp bài. |
| Edit | Undo/Redo, Chọn tất cả, Toggle comment, Tìm, Kiểm tra chính tả, Thư viện tham khảo local, AI sửa nhiều tệp | **Tìm kiếm:** Tìm/thay thế, thay trong tệp đang mở, tìm trong dự án, tìm PDF. **Tùy chọn:** Autosave, Settings, AI settings. |

Đo độ rộng nhãn/phím tắt đã dịch, tái sử dụng hàng menu và cuộn dọc có giới hạn, dùng ngăn xếp parent/submenu của egui thay vì popup độc lập. Chỉ điều hướng không chạy lệnh. Không đổi quyền hay quy trình xử lý source/disk/recovery/registry/build/picker/network; lệnh tường minh vẫn qua guard cũ. Giữ đúng đối tượng file active, điều kiện reload sạch, xác nhận khi thoát, retex không lưu lâu dài và guard PDF cũ.

## Kết quả thực chạy local (25/12/2026)

[Manifest ca đo và hash bằng chứng](M1B-FILE-EDIT.manifest.json). Test control trên `d87e70b2dbcefa9dbc96a8838f1da27fec29be0f`, dựa trên palette đã kiểm tra `ee43a3b089b9b489e8d53f4dd2b84e5872e3e56d`. Thay đổi source duy nhất sau đó đến source raster `2a74b6290b44e9ed98e0833aa3d9d29662ce4864` là test chụp synthetic tường minh ignored và helper output riêng. Manifest giữ đúng hai cây source thực chạy, hash source/fixture/log/ảnh. Chưa phải main tích hợp.

| Kiểm tra | Kết quả thật |
|---|---|
| Sáu menu EN/VI, sáng/tối, 900/1024/1920, 100/125/150% compact | 32/32 ca, 192 inventory root, **256 menu con / 704 quan sát lệnh con**. Kiểm đủ nhãn/điều kiện bật tắt, vùng tương tác đã cắt, chỗ vẽ nhãn/phím tắt/mũi tên, hover và Left native khi chuột đứng yên, focus category thật, Right mở lại, Escape về root và focus nút mở. Hai menu con toàn lệnh disabled ở ca không có tab active. Hai test Rust pass, một raster cũ ignored; 60,88 s. |
| Viewport ngắn riêng + kích hoạt an toàn | Hai test Rust EN/VI 900×480 và 900×600: vị trí menu con, chỗ vẽ nhãn/phím tắt/mũi tên, Back/Right/Escape, New LaTeX project bằng chuột/Cancel, Replace in open files bằng AT/Cancel; 3,24 s. |
| Các đường vào và guard cũ | Cả bốn test M1a pass (1,18 s): viewport ngắn thật/cuộn/dirty Quit Cancel, New file gốc, comparison/reload sạch đối tượng active, recovery/no-active. Hai test PDF Find đã sửa pass (6,73 s) qua Edit → Search, gồm ID cũ; chạy lại test quan sát 12 ca (2,82 s). Catalog/phím tắt đủ 22 ID và test Ctrl-K cũ pass. Palette View chuột và AT vẫn 32/32 mỗi loại. |
| Clippy nghiêm ngặt toàn workspace, mọi target | Pass trên cả hai source. Inventory UI 468 ở source control; source sau thêm một test raster ignored tường minh, chạy thật (468 test khác filtered). |

**Mật độ menu thực đo.** File rộng 275–277,219 điểm logic, cao 400; Edit 217–290 ×356. File có 14 hàng root kể cả sáu nhóm (13 trên Windows), ba hàng ban đầu bị cắt bởi viewport cuộn giới hạn; baseline cũ 23 hàng, 11 bị cắt. Edit có 10 hàng root kể cả hai nhóm, không hàng root bị cắt. Menu con rộng 214–281 điểm; không hàng con nào thiếu vùng tương tác đầy đủ trong 256 inventory. Đuôi File vẫn bấm/cuộn và dùng phím thật được.

## Rà ảnh và giới hạn

Renderer Vulkan thật chụp 40/40 PNG đúng kích thước logical/physical trong 16,30 s: tám ảnh root File/Edit cặp ID lịch sử và 32 ảnh menu con chỉ có ở hiện tại (tám nhóm × bốn tổ hợp EN/VI, theme và chiều rộng). Sau khi chụp từng menu con đã focus mục cuối thật, kiểm Left native khi chuột đứng yên; cả 40 đều trả focus root khi Escape và giữ source/disk/PDF fixture. Kiểm đúng hash tám cặp PNG/JSON lịch sử và toàn bộ PNG/JSON hiện tại; PDF synthetic và ba file nguồn tracked khớp baseline. Rà 10 contact sheet và mẫu ảnh toàn cửa sổ compact/wide: pane vẫn bo góc, tách biệt, nhãn/phím tắt đọc được, có chỗ mũi tên và focus ring, không thấy đè nhau. File vẫn cuộn giới hạn. Không cập nhật golden.

ID ảnh đối chiếu lịch sử từ `756a028` thời PR70 (trước toolbar thích ứng PR71), nên chỉ đối chiếu hình học menu, **không quy mọi khác biệt pixel cho R1 này**. Menu con mới không có ảnh lịch sử đối ứng. QA native WM/IME/AT, gate tích hợp và CI đúng commit vẫn tách riêng. Không dự án người dùng hay quyền mới.

Ứng viên [M1b-2](M1B-OTHER-MENUS.vi.md) riêng phụ trách bốn menu editor còn lại; File/Edit vẫn thuộc phạm vi này.
