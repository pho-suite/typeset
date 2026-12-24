# VUX-2a điều chỉnh — giữ pane workspace bo góc, tách biệt

[English](VUX2A-REFINED.en.md) · [Roadmap visual](OVERLEAF-UX-ROADMAP.vi.md) ·
[Baseline đối chiếu VUX-0b1](VUX0B-EDITOR.vi.md) · [Manifest bằng chứng](VUX2A-REFINED.manifest.json)

**24/12/2026, R1 candidate cô lập, đã kiểm focused và visual đối chiếu; full gate/merge/QA native còn chờ.**
Base đầu main `a1a5123b74ab28926dc8b5f636ac3bec0a587e65` (PR64), source focused `8941f4783b4dd8a079dff890ed08417d810c8ae1`. Base tích hợp `be68925b07f63a3509a45c464208d2134acbc54a` (M1a-1 PR65 đã merge), source test đúng `9cd0a52062324998d6277276699f0e786a4078d2`; range-diff cùng patch.
Sau khi xem hướng ảnh tổng hợp trước/sau, owner chốt lại lúc 21:47–21:48
local: cải thiện nhỏ thì được, giữ các pane bo góc và tách biệt. Candidate
workspace phẳng/vuông trước đó không được giao; không lấy runtime hay
ảnh golden từ candidate đó sang đây. Palette tím/lavender logo Typeset
PR63 đã merge và workspace bo góc cũ vẫn là cơ sở thiết kế.

## Phạm vi chủ đích nhỏ

- Giữ nguyên góc rail/sidebar, editor và PDF (`PANE` = 6pt), fill và
  separation cũ. Rail giữ blend riêng, inset trên/dưới 8pt và target 36pt.
  Không thêm seam rail/sidebar hay track tab mới; không thêm màu/role
  neutral. Giữ gap 4pt giữa pane, width mặc định/min/max và theo dự án,
  resize/thu gọn, inset nội dung PDF, caption và native fallback cũ.
- Rule header tab/editor/PDF/file hiện đã thẳng theo chiều dọc. Chỉ kéo dài
  nét vẽ hai separator 1pt hiện có ở sidebar (header và tree/outline)
  qua padding ngang 8pt sẵn. Nét liền nhẹ, không thêm biên hay đổi geometry;
  rect cấp phát, chiều cao hàng, token, vùng bấm và ID widget giữ nguyên.
  Giữ spacing, font, fill tab, marker chọn, thao tác file, vùng scroll,
  source/build/trust cũ.
- Delta runtime chỉ hai điểm gọi rule ở `shell.rs` và helper local ở
  `theme.rs`; `editor.rs`, `pdf_pane.rs`, titlebar, handler, preference/
  storage, dependency, gate và tolerance snapshot giữ nguyên. VUX-2b
  mật độ/overflow action và phase sau còn riêng.

## Điều kiện kiểm đúng candidate điều chỉnh

`crates/ui-egui/src/vux2a_refined_qa.rs` test app thật với source/config/PDF
fixture tổng hợp riêng, LineEditor mặc định production và texture hiện tại
đã nhận thật. Giữ các ca tương tác trước, nhưng kiểm đúng bán kính,
fill tách biệt và vị trí target **cũ**, không phải mặt phẳng. Harness VUX-0a,
VUX-0b1 hiện có và golden PNG từ main giữ byte-identical; không cần tạo lại.

1. Matrix 32 ca paint/geometry AccessKit thật: EN/VI, sáng/tối,
   logic 900×600/1024×768 ở 100/125/150%, 1366×768/1920×1080 ở 100%.
   Kiểm góc rail/sidebar nối như cũ, fill riêng, góc editor/PDF 6pt kể cả
   góc đầu toolbar PDF thật, inset rail đầu 8pt, Settings/Help cuối rail,
   tab file/rail chọn có tên và target không chồng, gap 4pt, không seam
   dọc rail hay đường biên mép resize thừa; rule header lệch ≤2pt với
   nét rule sidebar hết chiều ngang. Kiểm bytes project, buffer/revision
   sạch, PDF Unverified, không build trust/autosave.
2. EN Light/VI Dark resize thật splitter trái/phải bằng con trỏ, khung
   hẹp rồi mở lại không ghi đè width ưu tiên; ẩn/mở bằng AT thật và rail
   đứng riêng bo góc, disclosure tree/outline, mở file, popup file/More,
   Code↔Visual không đổi source, đóng tab buffer tổng hợp dirty với Cancel
   thật giữ draft và bytes project không đổi. Lifecycle/navigation giữ cũ.
3. Chạy lại 24 ca compact VUX-0a và 120 ca VUX-0b1 giữ nguyên; guard
   rail/split/dirty/titlebar/PDF fit cũ; chụp 48 trạng thái VUX-0b1 mới
   dùng cùng fixture tổng hợp/recipe riêng. So với baseline PR64, gồm
   geometry chọn (không chủ ý dịch), hash source/state và viền bo góc,
   hai theme/locale/DPR. Kiểm không mất/clipping control hay suy diễn sai
   về marker/texture PDF hoặc gutter headless trong suốt. Test snapshot
   thường không cờ update trước; chỉ tạo lại đổi có chủ ý đã review tường
   minh nếu cần. Không thay golden đang pass chỉ vì khác nhẹ pixel.

## Kết quả focused và đối chiếu thực tế

| Kiểm | Kết quả |
|---|---|
| Focused đầu trên PR64 | **24/24** test Rust (32 ca geometry, hai tương tác EN Light/VI Dark, VUX-0a 24 compact, 21 guard hiện có khác); Clippy workspace all-target nghiêm pass |
| Tích hợp trên PR65 | **8/8** test Rust (32/32 geometry + 2/2 tương tác + 24/24 VUX-0a + 120/120 ca tham số VUX-0b1, và 4/4 M1a), 62,85 s; inventory engine 372, project 37, UI 451; Clippy workspace all-target nghiêm pass |
| Raster VUX-0b1 giữ nguyên | **1/1** test Rust ignored chạy tường minh, **48/48** PNG trong 29,23 s, cùng năm fixture và plan byte-identical |
| Snapshot thường, không cờ update | **22/22** (11 engine + 11 UI gồm tám phép so ảnh thật), `REQUIRE_SNAPSHOTS=1`, không output `.new`, sáu hash golden byte-identical với PR64/PR65. Không tạo lại. |

Lượt compile tích hợp đầu dừng trước test do áp lực RAM local. Lượt lại
cùng graph offline một job ở mức ưu tiên CPU thấp hơn, pass; không đổi
code/profile/flag. Log và 48 hash trước/sau ở [manifest](VUX2A-REFINED.manifest.json).
48 ảnh dùng [đúng recipe/renderer VUX-0b1](VUX0B-EDITOR.vi.md)
(Vulkan/lavapipe, fixture tổng hợp và recovery tạm riêng). Không dùng
project thật, desktop native, compiler hay mạng.

Review đủ 48 frame ghép trên 12 contact sheet và crop rule phóng to:
góc 6pt cũ, fill riêng, gap 4pt, rail, tab và các control chụp được giữ
nguyên. **Toàn bộ geometry AccessKit chọn và metadata trước/sau bằng
nhau** trừ timing. 16 ảnh Files gập/Focus byte-identical. 32 ảnh còn lại
mọi pixel chênh kênh >2 chỉ nằm ở hai đầu 8pt của đúng hai rule ngang cũ:
tại 1× đúng 32 pixel, 125%/150% có khử răng cưa lần lượt 120/96. Ví dụ
Code/split compact 1× chỉ đổi x60–67 và x244–251 tại y84/y345; rộng x60–67
và x324–331 tại y84/y609. Delta kênh tối đa 39; **0** pixel vượt 40
(threshold snapshot giữ nguyên) trong cả 48. Không chủ ý dịch geometry,
không thấy clipping/chồng mới; thay đổi nhỏ, không redesign pane.

PDF-only 900 vẫn thấy marker ở ~170%; 1920 view 400% vẫn marker ngoài
viewport như PR64. Texture đã nhận/Unverified không chứng minh fit/anchor/
nội dung đúng; gutter headless trong suốt không phải chrome native. Timing
fixture tới PNG, không phải latency interactive. Full security gate,
merge và nghiệm thu WM/DPI/IME/AT native còn chờ. Không dùng golden hay
artifact candidate vuông bị từ chối.
