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

## Candidate triển khai VUX-2c1 (đã pass focused test)

Nhánh con R1 riêng chuyển dải Find hiện có xuống dưới hàng Compile giữ
nguyên trong pane PDF. Đo min field, mặt icon cũ và nhãn count rộng nhất
theo giới hạn 500 match giữ nguyên; dành chỗ trước/sau/đóng trước width
field ưu tiên 200 điểm vốn có, chỉ xuống hàng phụ có wrap khi không đủ
min một hàng đo thực. Giữ callback query, submit, điều hướng, đóng,
Escape và điều kiện bật/PDF đã nhận hiện có. Scope ID control tạm theo
display generation đã nhận; không đổi nguồn, build, freshness, palette,
pane, cửa sổ native, persistence hay quyền.

**Bằng chứng focused sớm đã chạy thật:** test đúng
`29bb9346805dae6175e7956d024f176299f9fcbc` trên candidate R0 chưa merge
`25c91df96218aa298593e6adc0f3b73f9e4bd307`. Sửa giả định số glyph ban đầu
chỉ ở test mới; runtime layout không đổi. Filter bốn test `pdf_find`
pass trong 9,22 s (454 UI filtered). Cả 12 ca strict compact đạt hit
thật đầy đủ, focus Craft thật, gõ `p` (match thực **1/3**), Enter/Shift+Enter,
chuột trước/sau/đóng, Escape và trạng thái source/PDF nguyên vẹn.
PDF thay thế thật có marker năm glyph P/p: nhận key/generation mới,
mở lại Find vẫn **1/5** khi phát lại ID AT Next/Close cũ, rồi Next
hiện tại đưa tới 2/5.

Harness quan sát R0 riêng không đổi, chạy lại trên candidate sau sửa:
cả 12 field trống và Close có hit đầy đủ. Trước: chỉ thấy 8/200 điểm
field, Close hit rỗng. Sau: viewport 900 field 142 điểm (x576–718),
Close x722–746; viewport 1024 field 170 điểm (x672–842), Close x846–870;
cả các control trong hit rect thật, ở hàng y86–110 dưới Compile. Bấm
chuột Close thành công 12/12; harness R0 cũ vẫn không gõ hoặc test Escape
vì đối chiếu root-ID memory focus bảo thủ. Test strict riêng ở trên
xác minh focus Craft và input thật.

Module liên quan `pdf::`: 15 pass (3 ignore cần GPU; một Find test trùng
filter bốn test). Regression selection/annotation qua accepted generation
hiện có: 1 pass. Tổng 20 lượt, 19 test pass riêng; inventory UI 458.
Clippy workspace all-target `--locked --offline -j1 -- -D warnings`
pass. SHA-256 log đúng (focused / module PDF / generation / Clippy):
- `6457e8a906da8e2bf3a99d64cf367ee0c72f5af058b948543d9925bceaa3babd`
- `8ef474c8ba2177e65b4fbbdf08d7679bf1c2c776b9d5f864ebaa37a5b87c1298`
- `754a5cdc220a676c5a92886583cff463a7c8b34156fe0963d83babc89edc717c`
- `30d24efd81353358fa6f88963027870a4e4f23effdf0a2b3d5d57838cb7dd115`

Log thô giữ riêng. Full gate/CI, chạy đúng trên parent đã merge, review
độc lập cuối và evidence hình tương đương còn riêng. Không tuyên bố
raster/golden/hiệu năng hoặc QA native; giữ nguyên quan sát R0 và
manifest lịch sử ở trên.
