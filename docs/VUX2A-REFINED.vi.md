# VUX-2a điều chỉnh — giữ pane workspace bo góc, tách biệt

[English](VUX2A-REFINED.en.md) · [Roadmap visual](OVERLEAF-UX-ROADMAP.vi.md) ·
[Baseline đối chiếu VUX-0b1](VUX0B-EDITOR.vi.md)

**24/12/2026, R1 candidate cô lập, chưa test hay merge.**
Base main `a1a5123b74ab28926dc8b5f636ac3bec0a587e65` (PR64 đã merge).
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
VUX-0b1 hiện có và golden PNG từ main giữ byte-identical đến khi review thật.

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

Candidate điều chỉnh này chưa compile, chụp GPU, update golden hay chạy
full gate. Ghi kết quả/hash thật riêng trước merge; nghiệm thu native
WM/DPI/IME/AT còn mở.
