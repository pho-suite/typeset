# VUX-0b3b — quan sát tìm trong PDF ở viewport compact

[English](VUX0B3B-PDF-FIND.en.md) · [Manifest](VUX0B3B-PDF-FIND.manifest.json) ·
[Roadmap giao diện](OVERLEAF-UX-ROADMAP.vi.md)

**24/12/2026 — bằng chứng R0, không phải pass layout.** Chạy đường
Sửa → Tìm trong PDF hiện có của workspace thật trên main đã rà
`af024ab548d6fbae66223ec9f35d991828d7941d` (PR66), harness đã test đúng
`8e5492b07e1a060316ab46ead39978f4828050a0`. Sau đó thay đổi chỉ test
được rebase nguyên trạng lên main PR67; quan sát vẫn từ SHA đã test,
không phải lần chạy mới trên bản rebase.

Một Rust test focused đạt trong 2,19 s, 451 UI test filtered. Mười hai
ca logic riêng (900×600 và 1024×768, EN/VI, theme sáng, 100/125/150%)
dùng PDF tổng hợp một trang có marker thật, Code LineEditor mặc định
production và workspace thật. Không GPU, màn hình native, compiler,
build trust, mạng, cập nhật golden hay dữ liệu user.

| Viewport logic | Số ca | Bound field và hit clip thật (điểm x) | Bound nút đóng và hit |
|---|---:|---|---|
| 900×600 | 6 | 876–1076; hit 876–884 (8/200) | 1080–1104; clip kết thúc 884, hit rỗng |
| 1024×768 | 6 | 1000–1200; hit 1000–1008 (8/200) | 1204–1228; clip kết thúc 1008, hit rỗng |

**12/12 ca có lỗi overflow thật.** AccessKit báo field hiện và focus,
nhưng đối chiếu focus-candidate/memory egui thật không xác minh được
focus bàn phím. Chỉ 8 trong 200 điểm field có hit clip dương; nút đóng
không có. Không thử gõ query, bấm chuột trước/sau, bấm đóng hay Escape;
không chứng minh tìm bằng bàn phím hỏng hoặc kết quả/điều hướng đúng.
Test ghi trung thực khi count/nút điều hướng vắng. Cả 12 giữ nguyên
text buffer active, cờ sạch, revision, byte source/config/PDF, key PDF
đã nhận Unverified và display generation; không build hay dialog.

[Manifest](VUX0B3B-PDF-FIND.manifest.json) ghi cả 12 quan sát thật,
provenance source test và hash log focused. Log thô riêng trong target
ignore. Test pass gate quan sát/bất biến, không phải geometry hoặc QA
native. Không thay thế bằng chứng PDF toolbar/log/zoom/guard của VUX-0b3.

**Mục đầu VUX-2c:** giữ semantics tìm kiếm và đường lệnh cũ, chuyển
riêng dải Find hiện có xuống dưới Compile/options để dùng toàn bộ
chiều rộng toolbar PDF, dành chỗ đúng kích thước đo cho count và
trước/sau/đóng rồi cho field dùng phần còn lại. Lặp đúng matrix với
assert nghiêm ngặt hit thật, focus, gõ query, trước/sau, đóng và Escape.
Giữ guard PDF đã nhận và source, palette và pane rời bo góc. Không thêm
command hay persistence.

## Candidate triển khai VUX-2c1 (chưa test)

Nhánh con R1 riêng chuyển dải Find hiện có xuống dưới hàng Compile giữ
nguyên trong pane PDF. Đo min field, mặt icon cũ và nhãn count rộng nhất
theo giới hạn 500 match giữ nguyên; dành chỗ trước/sau/đóng trước width
field ưu tiên 200 điểm vốn có, chỉ xuống hàng phụ có wrap khi không đủ
min một hàng đo thực. Giữ callback query, submit, điều hướng, đóng,
Escape và điều kiện bật/PDF đã nhận hiện có. Scope ID control tạm theo
display generation đã nhận; không đổi nguồn, build, freshness, palette,
pane, cửa sổ native, persistence hay quyền.

Test strict full-shell mới đòi cả 12 ca compact tương đương có hit thật,
focus field Craft thật, gõ marker có match, Enter/Shift+Enter và chuột
trước/sau/đóng, Escape, trạng thái source/PDF nguyên vẹn. Một ca thay PDF
tổng hợp riêng mở lại Find rồi phát lại ID AT Next/Close cũ; không được tác động lên PDF mới đã nhận. Còn chờ focused/full
gate thật, review độc lập và evidence hình tương đương; quan sát R0 bên
trên giữ nguyên.
