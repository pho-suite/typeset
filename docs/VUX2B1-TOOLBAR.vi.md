# VUX-2b1 — toolbar editor thích ứng, bằng chứng đối chiếu

[English](VUX2B1-TOOLBAR.en.md) · [Roadmap giao diện](OVERLEAF-UX-ROADMAP.vi.md) ·
[Baseline trước](VUX0B-TOOLBAR.vi.md) · [Manifest sau](VUX2B1-TOOLBAR.manifest.json)

**24/12/2026, candidate runtime R1.** Triển khai và chạy local trên main
`d654d63ae2ec0cf3b70be6046f30ef28978b071f` (PR68) cùng candidate đúng
`dc4b4fafb186836629d7317e91986698de7c847c`, tree
`1d0c081aaace145c73375dcd298be349f996c0a1`.
Sau khi xem bốn diff snapshot thường, chỉ chấp nhận output render đúng;
sáu commit sau đó rebase nguyên patch lên main PR69
`cae9c2e0a121725dab7f5e11376c93bd0b1c17b9`.
Test đúng head sau copy trên `93893758a2760cbe88cf07c6db06a9fb0a4df197`
sau đó đã pass (bên dưới). Bảy commit rebase nguyên patch lên main PR70
`b54085bbc1243ed1fea98fcdf5ee5bc93a7062b8`. Vẫn cần full gate tích hợp
đúng head cuối/CI/review độc lập. 32 ảnh giữ source thực tế đã chạy; sửa
geometry PDF Find riêng của PR70 thuộc dải tìm đang mở, không phải toolbar này.

## Thay đổi và kết quả focused thật

Ưu tiên width logic đo thật cho Undo/Redo, More, switch Code|Visual theo
locale và Find hiện có. Lần lượt đưa trọn nhóm Heading, Bold+Italic,
Settings, Bullet+Numbered ra trực tiếp nếu đủ chỗ; phần format bù chính
xác nằm trong More. Settings vẫn có đường Edit nếu icon trực tiếp vắng.
Giữ gate lệnh LaTeX/Typst, xử lý Visual/source, pane bo góc tách biệt,
gap 4 điểm, palette, shortcut, guard source/build. Khi core quá hẹp có thể
dùng hai hàng; dải icon nâng cao có thể wrap. ID lệnh gắn với owner/partition
toolbar và đích ngữ nghĩa, không gắn vị trí tái sử dụng. Khi đổi partition,
file/project hoặc Esc chỉ đóng popup thuộc toolbar đó. Một intent trì hoãn
dùng handler guard đang có, không ID lệnh hay persistence mới.

| Phần local thật trên `dc4b4fa` | Kết quả |
|---|---|
| 4 test Rust thường: boundary nhóm đo thật, action/resize/hủy/Undo + text gõ, click đuôi popup compact, đích hàng cũ sau resize/tab | **4/4**, 1,12 s |
| Geometry chọn lọc đối chiếu + hủy popup thật | **80/80** ca tham số, **160/160** mở popup và Esc đóng thật |
| Format chính xác và Undo hiện có | **20/20** vòng edit/Undo, 16 AT + 4 click Numbered con trỏ thật (2 trực tiếp, 2 overflow) |
| Raster wgpu thật đối chiếu (chạy test ignored rõ ràng) | **32/32** PNG, không thiếu; 13,39 s |
| Regression compact VUX-0a + VUX-0b1 | **24/24** (4,01 s) + **120/120** (50,19 s) |
| Clippy nghiêm ngặt workspace/all targets/offline/locked/-j1/`-D warnings` | PASS, 11,22 s |

80/160/20 chung một test Rust thường (38,13 s), không phải 260 test Rust
riêng. Inventory phát hiện trên source đã chạy: engine **372**, project
**37**, UI **459**; không phải tất cả đã pass trong lượt focused, base
UI 455 + 4 test thường mới. Lượt tích hợp focused sau rebase PR69 phát hiện UI 460, gồm test R0
PDF Find riêng. Rebase PR70 cuối phải kiểm lại inventory chính xác. Test riêng ban đầu chưa thấy node
AT Math ngay frame sau mở More; assertion bounded một kích hoạt cuối thấy
20/20 popup More thật mở ngay pass 1 và Math thật duy nhất, enabled ở
pass 2, không click lặp hay sửa source. Geometry live vẫn yêu cầu widget
thật enabled, đường bù đúng và hit rectangle clip an toàn thay vì suy đoán
từ bounds AT dương.

Giữ mọi roundtrip trước: edit source đúng mong đợi, một Undo thật; buffer
mở khác, source/config/PDF trên đĩa, trust/build không đổi. 4 test press/
release Numbered con trỏ thật kiểm đúng một revision tăng cho edit và một
cho Undo, dùng widget trực tiếp hoặc overflow thật theo nhóm đo được.
16 ca AT kiểm source đúng và một Undo, không khẳng định delta revision
chính xác. Esc hủy thật không đổi source/revision. Test row cũ và text
Space/Unicode mới giữ source, owner đích và guard handler.

## Raster trước/sau và geometry thật

Byte plan, 32 case ID, ba hash fixture sinh, cấu hình renderer/font giống
[manifest trước](VUX0B-TOOLBAR.manifest.json). Manifest sau giữ geometry
thật, widget/hit bounds sau clip, nhóm trực tiếp, hash PNG/metadata và so
sánh pixel RGBA decoded.

- 900 Code/split LaTeX/Typst: các nhóm tùy chọn vẫn nằm nơi overflow thích
  hợp (Settings qua Edit); 14/16 cặp PNG hẹp giống từng pixel, hai cặp tối
  HiDPI khác chỉ 1 và 2 pixel với delta kênh dưới 40. Hàng Normal vẫn
  rộng 586 pt, khoảng 600 pt gồm padding; chưa sửa width popup ở đây.
- 1024 Code/split geometry thật: 12 ca EN được Heading riêng; 12 ca VI
  cần toàn bộ overflow do switch bản địa hóa rộng hơn. Cả ma trận 36 ca
  không nhóm trực tiếp tùy chọn, 12 Heading riêng, 32 toàn bộ bốn nhóm.
  Ở Code rộng và Visual editor-only đã test, cặp danh sách chuyển ra
  cạnh Heading/B/I/Settings, More còn lệnh insert nâng cao khác. Đuôi More
  là Table, không còn Numbered; giữ gate Typst thật. Popup Heading 1920
  còn sáu hàng, rộng 586 pt. Width/focus polish riêng.
- Mọi pixel delta kênh >40 của 16 ca rộng/Visual có đổi nằm trong vùng
  toolbar/popup x527–825, y101–164 (physical 100%; Heading rộng chỉ
  x534–612, y101–112). Không đổi style pane lớn.
- Cả **12** crop marker PDF raw split rộng `[1150,160,1800,500)` giống
  decoded trước/sau (SHA-256 RGBA
  `42416a477f0ea6d682e41589c2b2faa3da71b0403147420a80c26f81c68a745f`,
  1589 pixel tối opaque mỗi ảnh). Texture PDF adopt Unverified thật đã
  kiểm, không compile; không chứng minh toàn nội dung/anchor PDF.
  Quan sát PDF-only 400% marker ngoài vùng nhìn từ VUX-0b1 là trạng thái khác.
- **0/160** ca focused và **0/32** hủy raster bằng Esc trả focus về trigger
  ở frame đo. Width và trả focus là đích tinh chỉnh toolbar sau, không
  nói đã sửa. Điểm ngoài (4,4) là RGBA trong suốt (0,0,0,0) trong cả
  32 raw headless, không chứng minh diện mạo resize/compositor native.

## Review snapshot thường

Lần đầu chạy filter snapshot thường bắt buộc có engine 11 pass, UI 5
pass và 6 fail; thực tế **bốn** file vì TextEdit và LineEditor so cùng
golden editor. Comparator 1280×720 đánh dấu pixel nếu delta kênh tuyệt đối
**>40**, fail nếu hơn 18/921600 pixel ở ngưỡng đó. Diff thật:

| Golden | Pixel đổi >40 |
|---|---:|
| editor-dark.png | 170 |
| editor-light.png | 182 |
| setup-list-dark.png | 127 |
| setup-confirm-light.png | 137 |

Mọi pixel >40 nằm x526–604, y93–104, hàng toolbar editor thích ứng. 50
pixel đổi còn lại mỗi ảnh (split handle/separator) dưới ngưỡng (tối đa
39). Hàm snapshot setup cố ý render cùng app EditorOnly sau overlay modal:
hai ảnh setup đổi toolbar nhỏ bị dim, không đổi thiết kế dialog. Bốn cặp
ảnh cũ/mới đúng đã review; chỉ copy byte `.new.png` sinh thật đã kiểm
hash sang đúng bốn golden. Không regenerate rộng, không
`UPDATE_SNAPSHOTS`, không file tham chiếu/golden mới hay đổi golden
Gallery. Manifest ghi hai hash, bbox và số pixel. **Lượt tích hợp sau copy đã pass** ở đúng `93893758` trên main PR69:
22/22 test filter snapshot thường (engine 11, UI 11, hai backend editor/
setup/Gallery), không còn `.new.png`, 4 test candidate (1,17 s), 80/160/20
ca đối chiếu (38,81 s), 24 ca trước (3,97 s) và 120 (49,46 s), Clippy
nghiêm ngặt (10,44 s), 0 fail. Đây là lượt focused thật, không phải
full gate. Vẫn cần full gate và CI đúng rebase PR70; không render lại
hay đổi golden sau copy đã review.

## Tái lập và scope còn lại

Dùng công thức chạy riêng tư synthetic-only, offline trong
[VUX-0b2a](VUX0B-TOOLBAR.vi.md), một job compile/GPU độc quyền, không
chụp native, lưu source, build/compiler trust thật, network/provider hay
`UPDATE_SNAPSHOTS`. Chạy bốn test toolbar thường (filter
`editor_toolbar_`), `vux0b2_toolbar_geometry_and_cancel`,
`vux0b2_toolbar_pictures -- --ignored`, hai test compact trước, rồi
`snapshot` với `REQUIRE_SNAPSHOTS=1`, Clippy workspace nghiêm ngặt,
format/security gate và CI đúng head. Giữ manifest trước và source
capture gốc; ảnh raw/log là output ignored riêng tư. Thời gian setup đến
PNG sau (tổng 12,985 s, 246–869 ms/ca) không phải benchmark latency gõ/
native hay hồi quy.

Sáu menu gốc, tinh chỉnh width/focus popup và nhóm toolbar còn lại
(VUX-2b2), thay đổi PDF toolbar/Find, dashboard và toàn bộ nghiệm thu
native/WM/IME/AT là riêng. Không thêm dependency, feature, backend, quyền,
semantics ghi source hay mode editor thứ ba.
