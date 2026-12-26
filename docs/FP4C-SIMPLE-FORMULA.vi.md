# FP4c — chuẩn bị chỉnh công thức hiển thị đơn giản đã kiểm tra (R2)

[English](FP4C-SIMPLE-FORMULA.en.md) · [Roadmap tính năng](OVERLEAF-FEATURE-ROADMAP.vi.md) · [SDLC an toàn](SECURE-SDLC.vi.md)

**Phạm vi đã duyệt ngày 26/12/2026; chỉ chuẩn bị.** Main gốc
6527292ecea2e888c7c42ebf1adc8ab0ad4b359c. Equation Designer hiện chèn công
thức mới; helper structures cũ nhận nhiều loại math, chỉ kiểm cân bằng
ngoặc/một số dấu phân cách, trim nội dung sửa và so thân công thức cũ thay
vì toàn bộ tài liệu. Không dùng các đường đó làm quyền sửa fold Visual có
sẵn. Lát cắt này chỉ thêm module thuần riêng simple_formula.rs dưới
#[cfg(test)], không đổi đường cũ hay thêm lệnh runtime/UI/JSON/MCP.

## Grammar chỉnh sửa hẹp

- Chỉ đầu vào LaTeX (mode test rõ ràng, không suy đoán qua nội dung). Một
  biểu thức đơn giản trên đúng một dòng vật lý của equation không sao
  hoặc display ngoặc vuông đứng riêng. Hỗ trợ display gọn trên một dòng
  hoặc delimiter ở các dòng riêng, có dòng trống/comment tùy chọn.
  Equation đánh số cho phép đúng một dòng label literal phía sau (chữ
  ASCII, số, dấu hai chấm, chấm, gạch dưới hoặc nối). Không chỉnh inline,
  display đô la kép, environment sao/khác, display lồng/nằm giữa văn
  bản, thân nhiều dòng, label phức tạp/tùy chọn/trùng, Typst hay công
  thức ngoài phạm vi.
- Token biểu thức gồm chữ ASCII, số nguyên hoặc số có chữ số hai bên
  dấu chấm, + - = < > / *, ngoặc cong/nhọn cân bằng không rỗng,
  phép đặt cạnh nhau, tối đa một chỉ số dưới và một số mũ trên mỗi atom.
  Chỉ số là một atom/một chữ số hoặc nhóm ngoặc không rỗng; từ chối
  chỉ số nhiều chữ số không ngoặc. Chỉ đúng danh sách control word
  math_word: một số Greek/ký hiệu/tên hàm, toán tử hai ngôi/dấu,
  frac có hai đối số nhóm và sqrt có một. Không lệnh tùy ý, escape
  control-symbol, chế độ text, dấu chia hàng/cột, comment, newline,
  math Unicode thô hay padding ngang đầu/cuối trường sửa. Grammar
  token nhỏ có chủ ý, không tính toán đại số hay chứng minh semantics TeX.
- Giữ nguyên thụt lề, newline, delimiter, label literal, comment (cả
  comment sau biểu thức) và mọi byte khác. Dùng lexer hiện có để xác
  định ứng viên, kiểm context và range cả display; không tìm theo
  chuỗi công thức trùng. Plan thuần dùng một lần so toàn source đã xem,
  lex/kiểm lại chính bản ghép mới với start, end/body range theo độ
  lệch dự kiến và biểu thức mới. Từ chối stale kể cả no-op; nội dung
  giống hệt không tạo bản thay thế.
- Context lexical có giới hạn: source tối đa 256 KiB, 256 dấu mở
  math/environment/literal tiềm năng, 2.048 backslash; 128 ứng viên,
  16 KiB mỗi display, 4 KiB biểu thức, 1.024 token, sâu tối đa 8,
  quét argument context 4 KiB, label 256 byte. Chỉ nhận control/
  environment bên ngoài thuộc danh sách rõ ràng. Argument bắt buộc có
  ngoặc trên một dòng; từ chối lệnh lạ, nhóm/kết thúc tường minh,
  định nghĩa macro, điều kiện, catcode, tiền xử lý ^^ thô (kể cả
  comment), CR đơn/ký tự control, context mơ hồ/mất cân bằng. Khi có
  document wrapper, phải là một wrapper duy nhất ở mức gốc, chỉ xét
  thân document; fragment top-level không wrapper vẫn được. Bỏ qua
  comment/literal được phân cách rõ; listing không nhận option có thể
  chạy TeX (minted chỉ cho argument ngôn ngữ đơn giản), từ chối alltt.
  So control word trong math ẩn với danh sách kiểm tra rộng hơn nhưng
  không cấp quyền chỉnh; từ chối lệnh chủ động tùy ý. Bỏ wrapper chính
  xác của math ẩn trước khi kiểm argument: frac/sqrt, label/text/style/
  tag/brace phải đủ nhóm bắt buộc có giới hạn; số mũ/chỉ số phải đủ
  đối số; left/right phải có cặp delimiter cụ thể. Array/subarray/
  alignedat lồng cần đối số cột/số lượng đơn giản; tabular/tabular*/
  minipage bên ngoài cần cột/kích thước literal trên một dòng và tối
  đa một vị trí tùy chọn đơn giản. Từ chối argument thiếu/dở dang và
  #/$ chủ động thô trong math ẩn, giữ nguyên phần lân cận chỉ đọc
  hoàn chỉnh. Comment không thể đóng ngoặc/environment thật.
- Kiểm lexical cố ý bảo thủ, có thể từ chối toàn tài liệu khi có
  lệnh lạ, đối số/phần math phức tạp, tùy chọn literal hoặc context
  mất cân bằng. Không khẳng định semantics lớp/package/macro đã cài
  hay file include bên ngoài. Code là đường giữ nguyên nguồn; đây
  không phải ranh giới bảo mật để chạy TeX.

## Gate giao dịch và nghiệm thu

Trước runtime, dùng guard tài liệu/giao dịch kiểu dữ liệu chung FP4a đã
được chấp nhận, không tạo quyền riêng dựa vào parser. Xác minh root dự
án, phiên/epoch mở, identity/path tài liệu LaTeX active, revision,
source/range chính xác đã review, grant dùng một lần, không draft hay
công việc xung đột. Từ chối stale/replay, đổi tab/dự án/mở lại, source
trùng ở tài liệu khác, cấu trúc không hỗ trợ. Apply rõ ràng tạo đúng
một edit chưa lưu qua Undo/refresh và manual-save exclusion chung cho
đúng tài liệu đích. Kể cả khi autosave/build-on-save bình thường đang bật,
giữ đích ngoài luồng tự động cho đến Save tường minh. Undo tường minh
qua giao dịch chung đã kiểm khôi phục đúng byte, dirty state và exclusion
trước đó. Cancel/no-op/reject không dirty hay tiêu Undo. Không có đường
tự động Save/compile/preview mới, tự cấp quyền, IO tệp hay mạng. Tài liệu
khác giữ hành vi đã thiết lập; không ngầm bật autosave hay preview đã trust.
Không thêm renderer,
dependency, schema, quyền, API, UI hay lưu trạng thái trong lát cắt này.

Nghiệm thu UI sau tích hợp: thao tác chỉnh fold có tên thật qua chuột,
Enter, AccessKit, EN/VI compact/wide sáng/tối; byte và disk giữ nguyên
khi autosave tắt; Cancel/Escape/Undo, stale/no-op và quyền sở hữu;
Code fallback và Insert Equation hiện có không đổi, vòng đời PDF bình
thường. IME/AT native, nghiệm thu ba hệ điều hành riêng.

## Bằng chứng thuần, chưa hoàn thiện runtime

Mã/test cuối 94d8b911648c3c76f87babf4d995f934a330676f kiểm đúng
simple_formula.rs và tex_lexer.rs hiện có bằng Rust harness độc lập
trong namespace offline, che home/mạng/user, HOME/TMP/XDG/DBUS riêng,
source checkout chỉ đọc, không dùng nguồn người dùng/TeX compiler/mạng/GPU.
14 đạt, 0 lỗi (12 test công thức và 2 lexer), mã thoát 0.
Log dot-fp4c-94d8b91-pure.log SHA-256
8aadf9eb6adc618e05b75702a4b4e50aa1a78708f074ba6958953929f973a35a.
Review độc lập thấy argument thiếu trong math ẩn và tabular/minipage
bên ngoài. Test-only đỏ 5ccda20 tái hiện 17 math sai và 5 environment
sai vẫn được nhận, 12 đạt / 2 lỗi, mã thoát 101.
Log dot-fp4c-5ccda20-pure.log SHA-256
641f3c261920c452cb4973502418cbda5e469576c47522aa1f8dc73c3cdc8cae.
Source cuối từ chối đủ 22 ca và giữ 8 lân cận chỉ đọc hoàn chỉnh.
Source trước abd199d đạt 11/11.
Source đầu 3ab5168 đạt 10/10; guard argument/literal/context chặt hơn
835fa66 cho 10 đạt và một assertion cũ lỗi (đòi kết quả rỗng thay vì
Error bảo thủ với argument ngoài nhiều dòng). Test cuối đòi từ chối
những ca đó, vẫn đòi scan thành công rỗng với literal/comment inert và
cấu trúc lồng thông thường. Cảnh báo lexer chưa dùng trong harness
độc lập là dự kiến, không phải kết quả Clippy workspace. Vẫn cần test
workspace, Clippy nghiêm ngặt, full gate bảo mật, review độc lập, CI và
tích hợp FP4a/runtime. Hoàn tác bằng revert lát cắt test/tài liệu,
không chuyển đổi trạng thái.
