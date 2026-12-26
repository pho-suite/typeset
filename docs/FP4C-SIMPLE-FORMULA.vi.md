# FP4c — chỉnh công thức hiển thị đơn giản đã kiểm tra (R2)

[English](FP4C-SIMPLE-FORMULA.en.md) · [Roadmap tính năng](OVERLEAF-FEATURE-ROADMAP.vi.md) · [SDLC an toàn](SECURE-SDLC.vi.md)

**Phạm vi đã duyệt ngày 26/12/2026.** Main chuẩn bị thuần gốc
6527292ecea2e888c7c42ebf1adc8ab0ad4b359c. Equation Designer hiện chèn công
thức mới; helper structures cũ nhận nhiều loại math, chỉ kiểm cân bằng
ngoặc/một số dấu phân cách, trim nội dung sửa và so thân công thức cũ thay
vì toàn bộ tài liệu. Không dùng các đường đó làm quyền sửa fold Visual có
sẵn. Planner thuần test-only ban đầu được giữ và nay đi qua boundary Visual
chỉ sửa nguồn có kiểm tra. Đường chèn/structures cũ không đổi; không thêm
lệnh JSON/CLI/MCP hay compiler mới.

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
  comment/literal rõ; runtime chỉ nhận verb đủ delimiter và
  verbatim/verbatim* riêng dòng, từ chối minted/lstlisting/alltt.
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

Runtime dùng guard tài liệu/giao dịch kiểu dữ liệu chung FP4a đã
được chấp nhận, không tạo quyền riêng dựa vào parser. Xác minh root dự
án, phiên/epoch mở, identity/path tài liệu LaTeX active, revision,
source/range chính xác đã review, grant dùng một lần, không draft hay
công việc xung đột. Từ chối stale/replay, đổi tab/dự án/mở lại, source
trùng ở tài liệu khác, cấu trúc không hỗ trợ. Apply rõ ràng tạo đúng
một edit chưa lưu qua Undo/refresh và manual-save exclusion chung cho
đúng tài liệu đích. Kể cả khi autosave/build-on-save bình thường đang bật,
giữ đích ngoài luồng tự động cho đến Save tường minh. Undo tường minh
qua giao dịch chung đã kiểm khôi phục đúng byte, dirty state và exclusion
trước đó. Cancel/no-op/reject không dirty hay tiêu Undo. Không tự ghi
nguồn/PDF, compile/preview, cấp quyền hay gửi mạng mới. Pin nguồn kiểm
tra tường minh đọc file active; relocation neo comment và checkpoint
draft recovery sẵn có vẫn giữ cơ chế an toàn. Tài liệu khác giữ hành vi
đã thiết lập; không ngầm bật autosave hay preview đã trust. Không thêm
renderer, dependency, schema, quyền, API ngoài hay lưu trạng thái; chỉ
thêm action Visual phạm vi hẹp và hold đã nêu.

Nghiệm thu UI synthetic: thao tác chỉnh fold có tên thật qua chuột,
Enter, AccessKit, EN/VI compact/wide sáng/tối; byte và disk giữ nguyên
khi autosave tắt; Cancel/Escape/Undo, stale/no-op và quyền sở hữu;
Code fallback và Insert Equation hiện có không đổi, vòng đời PDF bình
thường. IME/AT native, nghiệm thu ba hệ điều hành riêng.

## Runtime Visual phạm vi hẹp

- Chỉ fold công thức hiển thị trực tiếp đủ điều kiện có **byte range dòng
  vật lý gốc** trùng duy nhất với ứng viên engine mới có nút Sửa phương trình.
  Range giữ indent/comment cuối/CR, không gồm LF cuối; toàn công thức và
  biểu thức có range riêng đúng. Không dùng nội dung hiển thị, thứ tự hay
  bản bỏ comment làm quyền. Dấu dollar/hash hoạt động, literal/control mơ
  hồ, wrapper document không riêng dòng, độ sâu sai đều fail closed. Runtime
  chỉ nhận verb đóng đủ delimiter hoặc verbatim/verbatim* riêng dòng theo
  guard dùng chung; từ chối minted/lstlisting/alltt và literal package mơ hồ.
  Grammar math lân cận giới hạn, không chứng nhận ngữ nghĩa TeX.
- Adapter Rust nội bộ dùng pin nguồn/đĩa, revision/activation và grant formula
  một lần; từ chối stale/cancel/replay. Modal có view không tái sử dụng và
  epoch action draft không wrap, cả A→B→A; pointer/AccessKit cũ không thể áp
  dụng draft khác. Cancel cũ khi modal cùng key được thay không hủy grant
  mới; dismiss thực sự hoặc đổi mode phải hủy grant. Không live preview
  hoặc route ngoài. Apply kiểm toàn
  source sau splice trước một giao dịch buffer; no-op/từ chối giữ Undo cũ.
  Undo riêng kiểm receipt đúng công thức, phục hồi byte, dirty và trạng thái
  loại khỏi autosave trước đó; generic Undo không bypass.
- Cả Apply và Undo (kể cả Undo về sạch) giữ riêng preview phương trình của
  tài liệu tác động, tách khỏi dirty/hold Save. Hủy tác vụ caret/Visual Math,
  bỏ wanted/queue Math, invalid cache layout trước paint tiếp theo; không
  đọc macro/math inputs hay khởi động Math worker mới trong lúc giữ. Hiển
  thị chú giải chữ. Code/Visual, ẩn/hiện, đổi tab/sửa source không bỏ hold;
  rename theo path, xoá/mở lại dự án thực sự xóa hold. Chỉ Save tường minh
  **nguồn dirty đúng path yêu cầu đã xác minh thành công** bỏ hold. Save
  sạch/no-op/một phần/khác path không bỏ hold. Undo về sạch vì vậy giữ
  preview tới lần mở lại dự án thực sự hoặc Save dirty đã xác minh sau đó.
  Recovery checkpoint an toàn sẵn có vẫn giữ draft nhưng không ghi nguồn
  hoặc PDF. Preview trusted của tài liệu khác, hình, Insert Equation Designer
  cũ, preference và quyền Compile tường minh không đổi.
- Nghiệm thu synthetic chọn đúng fold trùng với CRLF/Unicode, pointer/
  AccessKit/bàn phím và epoch draft, 8 profile EN/VI compact/wide sáng/tối và ca thực equation đánh số nhiều
  dòng giữ label/comment, Cancel/Escape, một Apply/Undo, đĩa/PDF không đổi trước Save, stale/context
  không hỗ trợ, dirty/hold cũ và receipt hết sau Save. Dùng texture/worker
  Math giả để test frame đầu held khi trusted; guard chặn trước khi đọc
  macro/chạy TeX thật trong test. Nghiệm thu native/IME/AT và ngữ nghĩa TeX
  tùy ý riêng. Rollback revert code/docs, không migration trạng thái/schema.

## Bằng chứng thuần lịch sử (trước tích hợp runtime)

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
workspace, Clippy nghiêm ngặt, full gate bảo mật, review độc lập và CI cho
exact runtime mới. Số test thuần lịch sử không phải kết quả runtime.
