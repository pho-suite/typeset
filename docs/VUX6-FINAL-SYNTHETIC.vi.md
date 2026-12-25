# VUX-6 — baseline UI tổng hợp bổ sung cuối (R0)

[English](VUX6-FINAL-SYNTHETIC.en.md) · [Manifest bằng chứng](VUX6-FINAL-SYNTHETIC.manifest.json) · [VUX-0a lịch sử](VUX0A-BASELINE.vi.md) · [Roadmap UI](OVERLEAF-UX-ROADMAP.vi.md)

**Trạng thái:** focused thật, regression cũ chọn lọc, strict workspace all-target Clippy, 48 ảnh render riêng tư và so sánh thị giác pass. Base main `16259d346902caeb4318ee161c2f93937a291840` (PR91), source test đúng `f51df9ab42ca1ce6207f02e3f1cce48b54dcd812`. Review tích hợp, full security gate và CI tách riêng. R0 chỉ thêm test/bằng chứng; không đổi hành vi sản phẩm, dependency, golden, gate hay bằng chứng lịch sử. Giữ màu tím/lavender theo logo, pane bo góc tách biệt, Code/Visual và action/guard hiện tại. M2 sở hữu kiểm chứng đầy đủ sáu menu/shortcut; VUX6 bổ sung bề mặt Layout trên thanh trên cùng và More.

## Kết quả kiểm tra thực tế

| Kiểm tra | Kết quả |
|---|---|
| Workspace | **36/36** EN/VI sáng/tối, logical 900×600, 1024×768, 1366×768 × 100/125/150%. 288 target thiết yếu map đầy đủ hit; 120/120 metric chữ yêu cầu paint đầy đủ target/clip (Layout compact là icon có tên). Pane bo 6 pt, fill tách và gap 4 pt, đường header đầy đủ/lệch trong 2 pt; Code↔Visual no-op, ẩn/mở panel và Focus/Escape thật, khôi phục tùy chọn pane. |
| More và Layout | **36/36 mỗi loại** Area đúng trigger, marker focus thật trước Escape; mọi Area nằm trong viewport. More 468/468 control đầy đủ hit, 156/156 metric chữ menu đầy đủ target/clip; Layout 324/324 control đầy đủ hit, 324/324 metric chữ row đầy đủ target/clip. Cả hai đóng 36/36; More trả focus live opener 36/36, Layout **0/36**. |
| Trạng thái style | **12/12** tại 1366 đủ locale/theme/DPR: pill Code được chọn rest, hover, giữ chuột chính và focus ring thật; contrast ink/fill paint thật tối thiểu **7,105 / 8,983 / 6,715:1**. Không đổi ngưỡng chữ enabled/focus/edge/layer. Copy Raw log trống disabled theo AT, ink dịu màu và clip thấy thật, contrast resolved tối thiểu 4,527:1; thử chuột và AT thật phát 0 mọi output command local. Không clipboard host/compiler thật, log populated hay Stop giả. |
| Bảo toàn | Cả 36 workspace +12 multipage giữ byte source/config/PDF, file set, buffer sạch, revision, caret/selection, key/generation/freshness PDF chấp nhận. Chỉ UI preferences fixture riêng tư, lock recovery thường rỗng, không draft/pending recovery/build worker. Cả 48 plate cũng giữ proof/caret; kiểm texture đọc thật ở 44 plate PDF hiện, không kiểm ở bốn plate Focus ẩn PDF. |

### Vị trí đọc PDF nhiều trang kích thước hỗn hợp (12/12)

Fixture bốn trang xác định tạo riêng trong test, xác thực marker glyph trích thật, trang có nội dung và MediaBox khác (360×940, 420×1240, 510×1060, 380×1120 PDF pt), chữ giữa và cuối. Không compiler/font ngoài hoặc PDF user. Worker kiểm chấp nhận trang 1 thật; chọn Fit width qua menu thật, vốn đã là mặc định (action idempotent, không gọi là chuyển trạng thái mới). Đến trang 2 bằng Next trực tiếp (sáu EN) hoặc zoom overflow (sáu VI); wheel tự nhiên dời vị trí đọc khỏi tâm. Thu logical 900/1024 rồi trở lại 1366, kéo splitter pointer thật (72 pt logical cả 12), wheel chủ ý và lệnh chọn trang mới rồi resize giữ texture/trang/anchor được chấp nhận, không gán state private. Next chủ ý và Previous sau đó đều qua overflow 12/12. Không đổi regression strict và ngưỡng y <4 PDF pt cũ; quan sát thực tế đều đạt:

| Chuyển vị trí đọc | Cùng trang và trong ngưỡng | Lệch y lớn nhất |
|---|---:|---:|
| Thu viewport | 12/12 | 1,082 pt |
| Trở lại rộng | 12/12 | 0,852 pt |
| Kéo splitter thật | 12/12 | 1,108 pt |
| Ý định wheel mới, resize | 12/12 | 1,501 pt |
| Ý định chọn trang mới, resize | 12/12 | 0,877 pt |

Bốn cặp ảnh rộng/compact 150% lệch y 0,609 PDF pt, chữ `READINGMARK2` vẫn thấy. Không phải kiểm compiler thật, thay PDF, stale Export, annotate/save hay kéo cửa sổ native.

## Finding R0, không sửa ở đây

- **Layout Escape mất focus:** 36/36 marker menu Layout đã có focus live, popup đúng owner đóng 36/36, nhưng cả ba cờ focus opener (AT, egui, Craft) đều false sau đó **36/36**. More trả focus đủ 36/36. Khoảng trống focus handoff riêng đã đo thật, không viết lại thành pass.
- **Quan sát mật độ:** Area Layout đúng 600×324 pt logical cả 36 (chiếm 2/3 chiều ngang viewport 900; ví dụ x180–780 ở VI Dark 900), dù cả chín row label/control đầy đủ thấy và hit. More rộng 230–294, cao 42–360. Có thể polish riêng, không phải blocker clipping/mất dữ liệu. Chưa đổi width.
- Tên AT splitter hiện có cố định `Resize panel` cả VI/EN. Đây chỉ là quan sát bản địa hóa tổng hợp.

## Bằng chứng raster riêng tư

48 plate: 20 Code/split (1366 cả ba DPR, 900@150%, 1024@125%); bốn mỗi More@900/150%, Layout@1024/125%, Visual/split@1024/125%, Focus Code@900/150%, ẩn file panel@1366/150%, và PDF nhiều trang trước 1366/150% và compact 900/150%. Mỗi nhóm đủ locale/theme. Renderer pinned làm tròn 1366×1,25 thành **1708×960 physical**; metadata mới VUX6 kiểm đúng làm tròn, không viết lại helper lịch sử.

Đúng công thức Vulkan/lavapipe phần mềm lịch sử: kiểm hash ICD JSON, gói Mesa, kernel, egui pinned, font/byte source và Cargo lock; hai biến driver, `LP_NUM_THREADS=2`, không desktop display, cache riêng. **12 cặp** Code/split lịch sử khớp trạng thái (1366@100%, 900@150%, 1024@125%), xác thực SHA PNG gốc và fixture một trang giống nhau; thay đổi tích lũy palette/chrome/toolbar đã merge, không phải delta sản phẩm riêng VUX6. Pixel giải mã khác 276.851–1.027.059 mỗi cặp (26,39–83,58%); manifest giữ delta geometry, bbox và hash chính xác. **36 chỉ có bản hiện tại**, không bịa before. Đã xem đủ 48 plate source trước qua sáu contact sheet, 12 cặp qua ba sheet ghép, ảnh nguyên kích thước wide high-DPI VI Dark, More VI Dark, Layout VI Light, Visual EN và hai view multipage EN rộng/compact. Render lại đủ 48 ở source cuối, xác thực nguyên byte khớp những plate đã xem; xem kiểm lại hai contact sheet mới (Layout/Visual và multipage). Hierarchy tím, pane bo góc tách biệt, mode chọn và marker thật thấy rõ; cả mật độ Layout rộng. Không commit PNG/PDF raw, đường dẫn riêng; không đổi golden/ngưỡng.

## Kiểm chứng và giới hạn

- Workspace focused `vux6_`: **2 pass / 0 fail / 4 ignored** (exact child và wrapper raster), 66,71 giây (36+12 ca tham số, inventory UI 510). Test ordinary cũ chọn lọc **13/13**: chín VUX1, một contrast layer, hai geometry/tương tác VUX2a (32+2 ca), VUX0a 24 ca compact. Strict all-target workspace Clippy `-D warnings` pass (3,25 giây); fmt/i18n/diff pass.
- `vux6_final_synthetic_pictures -- --ignored --test-threads=1 --nocapture`, thư mục ignored `target/vux6-final-*` mới private 0700, `REQUIRE_SNAPSHOTS=1`, không update flag: wrapper **1/1**, exact child 1/1, 26,14 giây. Workspace locked/offline một job; masked home/cô lập mạng & user namespace và exact child TMP/HOME/XDG/DBUS/PATH không executable cô lập ghi `ui.json` fixture theo PID khỏi test khác.
- Giữ riêng lần chẩn đoán: compile đầu fail bốn lifetime label test; lần cô lập đầu đến assert cuối nhưng loại nhầm lock recovery sạch thường; sửa chỉ chấp nhận đúng lock regular rỗng, không file khác/draft pending/checkpoint. Thử compile package-only dừng trước runtime vì feature khác; xác thực workspace graph warm ban đầu. Sửa làm tròn physical và barrier texture thật trước raster cuối. Không biến lỗi runtime thành pass.
- Gate tích hợp đầu đã chặn đúng việc dựng Color32 trong phép tính số của test. Source cuối chỉ tính mảng byte/luminance (cùng công thức và làm tròn), dùng token radius pane hiện có/assert 6 pt; bổ sung kiểu closure trước test. Chính sách static giữ nguyên và pass. Chạy lại mọi test và 48 raster thật: **36/36 workspace, 12/12 multipage, 12/12 record style số thật khớp hoàn toàn** source test trước `b74e3c732ee6aaace09a2ffd3dc572fa75694ba6`; **48/48 hash PNG, pixel RGBA giải mã và toàn bộ record đo khớp, 0 pixel đổi**. Manifest trước SHA `4f1b5cabd47a6e9a907b4fb0e1e7e760df07bb55949f5a6b042c35057896c0b1`, log trước và so từng raster lưu ở manifest cuối. Không đổi paint UI, ngưỡng, baseline hay chính sách.
- Đây chỉ là synthetic geometry/paint/input/AT offscreen Linux, không chứng minh native IME/AT/window manager/snap/resize/DPI/gutter, performance, cài đặt/recovery hoặc Windows/macOS. Không Settings/keychain/provider thật, file user, compiler/Stop, Export, trust hoặc clipboard host. Không đổi mã production/dependency/runtime/golden. Rollback bằng revert PR test/docs này, không di trú state sản phẩm. M2, full gate/CI tích hợp, nghiệm thu native tách riêng; polish mới cần duyệt riêng.
