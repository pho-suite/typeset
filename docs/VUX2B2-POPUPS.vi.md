# VUX-2b2: độ rộng popup Heading/More và focus khi nhấn Escape

[English](VUX2B2-POPUPS.en.md) · [Trước thay đổi](VUX2B1-TOOLBAR.vi.md) · [Đối chiếu từng ca](VUX2B2-POPUPS.manifest.json)

Ở workspace rộng 900 điểm, menu **More** cũ che phần lớn cây file: hàng menu rộng khoảng 586 điểm dù nhãn ngắn. Popup mới đo nhãn theo ngôn ngữ đang dùng, phím tắt, dải icon và lề. Trong các ca đã đo, **Heading** ở editor rộng dùng 214 điểm tính cả lề; **More** của LaTeX ở cửa sổ hẹp dùng 294 điểm. Đây là kết quả đo, không phải kích thước gán cứng. Các nút trực tiếp, pane bo góc tách biệt, lệnh và tài liệu đã lưu không đổi.

Sau khi focus mục cuối của menu, Escape trả focus về đúng nút đã mở; Enter mở lại ngay. Click bên ngoài, đổi file hay đổi cách phân nhóm toolbar không kéo focus về nút cũ.

## Kết quả thực chạy local

Các ca dưới đây chạy trên `4e997dc` dựa trên đầu PR71. Sau khi PR71 merge, chỉ hai commit popup được rebase lên `ed282eb`; toàn bộ cây mã tại `90c3af4` giống hệt cây đã test `838a8eb5c5d7d602572d6111f1c1d10e6cdf1ebf`. Manifest giữ đúng nguồn của lần chạy gốc, không gọi đó là ảnh chụp mới sau rebase.

| Kiểm tra | Ghi nhận |
| --- | --- |
| Test popup EN/VI | Tám fixture, 11 biến thể popup. Độ rộng ngoài theo điểm logic: Heading 214, More LaTeX hẹp 294, More Typst hẹp 262, More LaTeX rộng 230. |
| Mở/đóng | Mở bằng thao tác AT và chuột, focus mục cuối thật, Escape rồi Enter mà không đặt lại focus; kiểm tra giới hạn viewport, vùng bấm, chỗ cho nhãn/phím tắt. Một ca click ngoài thật xác nhận không giành focus. |
| Hồi quy toolbar | 80 ca hình học; 160/160 lần hủy trả focus (trước sửa 0/160); 20/20 ca sửa và Undo, gồm bốn lần bấm chuột vào danh sách đánh số. Bốn test adaptive toolbar cũng qua, gồm nút cũ sau đổi file/phân nhóm. |
| Hồi quy khác | 24 ca VUX-0a và 120 ca VUX-0b1 qua; Clippy nghiêm ngặt toàn workspace qua. Phát hiện 463 test UI, không có nghĩa đã chạy cả 463 ở bảng này. |
| Ảnh và snapshot | Đã chụp 32/32 ca Vulkan; 32/32 metadata sau sửa ghi nhận trả focus. 22 test thường khi lọc snapshot đều qua, không bật cập nhật. Không đổi golden. |

Manifest kiểm tra cùng kế hoạch chụp, cùng fixture synthetic với manifest trước, ghi hash ảnh/metadata và so sánh pixel RGBA đã giải mã. Các nút trực tiếp được harness ghi lại giữ nguyên cả vị trí lẫn vùng bấm. Năm cặp ảnh giống hệt; 27 cặp có thay đổi. Khác biệt rõ nhất ở cửa sổ hẹp: menu không còn tràn qua pane bên trái. More chỉ có icon của LaTeX ở cửa sổ rộng gần như không đổi vì trước đó không có hàng dài 600 điểm. Ảnh và log nằm trong thư mục target riêng không đưa vào Git.

Chạy lại ca tương tác bằng `cargo test --locked --offline -p pho-typeset-ui-egui vux2b2_owned_popup_width_and_escape_focus_reopen -- --test-threads=1 --nocapture`. Xem lệnh chạy ma trận hình học/ảnh với thư mục output riêng mới trong [baseline toolbar](VUX0B-TOOLBAR.vi.md). Đặt `REQUIRE_SNAPSHOTS=1`, không đặt `UPDATE_SNAPSHOTS`.

Đây là bằng chứng headless và kiểm tra giữ nguyên source/disk, không thay cho nghiệm thu window manager, IME, trình đọc màn hình native hay hiệu năng. Menu PDF, menu chính và việc đưa thêm nhóm lên toolbar là mục riêng. Vẫn cần gate tích hợp, review độc lập và CI trước khi merge.
