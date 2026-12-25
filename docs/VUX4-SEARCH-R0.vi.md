# VUX-4 Search — Baseline R0 synthetic (candidate)

[English](VUX4-SEARCH-R0.en.md) · [Roadmap visual](OVERLEAF-UX-ROADMAP.vi.md) · [Trạng thái](ROADMAP-STATUS.vi.md)

**Chỉ test/bằng chứng R0, chưa chạy.** Dùng panel Project Search thật trên main `bc7ec55fd465d6fea681c3c4f3425e0be4f24b99` (PR81), không mock hình, không gán report hay dùng editor khác. Giữ pane bo góc tách biệt (radius 6 pt, gap 4 pt) và palette tím/lavender logo; không đổi runtime. Fixture dự án synthetic riêng: PDF text tự sinh, buffer main dirty `đ K k kk`, một hit file khác và fixture danh sách dài giới hạn 64 dòng. Không dự án thật, provider, compiler, picker native, Find regex/Replace hay ghi source. Fixture strict shell ban đầu với 🦀 U+1F980 lỗi vì bộ font monospace cài đặt thiếu glyph này. Chỉ fixture mới dùng tiền tố đa byte một ký tự `đ` được hỗ trợ; offset ký tự và kiểm tra Kelvin/word/case giữ nguyên. Test Unicode 🦀 UI và engine cũ không đổi; không override tofu/chính sách font.

## Bằng chứng dự kiến

| Kiểm tra | Đường vào thật và ma trận |
|---|---|
| Có kết quả | 28 ca shell thật: 900×600/1024×768 × EN/VI × sáng/tối × 100/125/150%, cộng 1920×1080 @100% EN/VI × sáng/tối. Find literal Unicode không phân biệt hoa thường, nguyên từ trong buffer dirty; số kết quả từng file, identity AT, vùng tương tác/clip, quan sát galley/glyph thật. |
| Input/điều hướng | Tám ca compact/wide @100% EN/VI × sáng/tối: rail/search/toggle/result chuột thật; AT Focus, mũi tên, Enter/Space và Option-Space kèm sự kiện text không chèn source; đổi query/options làm report cũ mất hiệu lực, kiểm count hiện tại; đóng/mở lại giữ query; đuôi ban đầu chưa tiếp cận/không hit được (chỉ gọi là clip khi đo được), wheel thật đến đuôi rồi tới đúng dòng. Thêm hai ca compact không có project, control disabled. |
| Raster | Test ignored tường minh 32 ảnh renderer Vulkan thật: idle, no matches, Unicode dirty/grouped, long scroll tail, no project ở 900×600 EN/VI × sáng/tối @100% (20), có kết quả wide (4), có kết quả 900 ở 125/150% (8). Output riêng mới trong target ignored, geometry từng ảnh, plan, fixture, log. Không update golden. |

Phân biệt node AT vắng/trùng, node chỉ có AT (thiếu widget thì chưa biết hit/clip), clip widget thật và chữ thật vẽ khớp. Preview rút gọn không chứng minh tên AT đầy đủ được vẽ. Ghi riêng focus AT, egui và Craft lúc mở/mở lại; điều hướng bàn phím dòng kết quả phải có focus egui thật. Radius/gap là token cấu hình, không phải phép đo geometry. Trạng thái pending chỉ được lấy mẫu khi polling sau input, không phải mọi frame submit; fixture nhỏ có thể xong trước khi thấy Cancel. Không gán running/cancel/report giả hoặc khẳng định đã test hủy. Giữ test `project_search_controls_counts_and_keyboard_navigation`, Unicode và guard kết quả bên dưới. Full gate, review độc lập, chỉnh R1 theo kết quả đo, native WM/IME/AT và đề xuất R2 rộng hơn tách riêng.
