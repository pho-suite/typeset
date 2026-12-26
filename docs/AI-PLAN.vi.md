# AI trong PHO Typeset

**English:** [AI-PLAN.en.md](AI-PLAN.en.md)

**Cập nhật:** 2026-12-24. Ranh giới và trạng thái của tính năng AI. PHO Typeset dùng đầy đủ mà
không cần AI; mọi phần AI **tắt mặc định**.

[Chỉ mục trạng thái roadmap hiện tại](ROADMAP-STATUS.vi.md): tại main đã rà đến PR59
(gồm PR58), A0/A1/A2/A5 và siết protected-token A2 theo phạm vi đã merge với ranh giới
bên dưới. Trạng thái này không duyệt A3/A4 hay workflow AI mới.

## 1. Ranh giới bất biến

- Không gửi nội dung project nếu người dùng chưa xem **chính xác** request và bấm **Send**.
- Một request, không tool, không quyền file/shell/web cho mô hình; huỷ được; UI không bị khoá.
- Với **A5** chỉnh sửa nhiều tệp, người dùng chọn rõ các tệp nguồn được gửi (≤ 8 tệp, có giới hạn
  kích thước), xem đúng request trước khi Send, và mô hình trả về kế hoạch chỉnh sửa JSON. Chưa có
  gì được áp dụng, lưu hay build cho tới khi người dùng duyệt từng thay đổi; các thay đổi được duyệt
  áp dụng vào buffer chưa lưu thành một transaction có Undo. Bản sửa cũ hoặc mơ hồ bị từ chối.
- Không tự áp dụng, tự lưu hay tự build. Áp dụng chỉ sửa buffer chưa lưu và là một bước Undo.
- Khoá lấy từ biến môi trường của provider, hoặc sau khi người dùng bật opt-in thì lưu trong OS
  keychain. Không ghi khoá vào project, `ui.json` hay log. Provider, model và base URL được lưu
  trong cài đặt UI cục bộ; khoá thì không.
- Nội dung trong bản thảo, comment, log và các tệp được chọn là dữ liệu, không phải chỉ thị.

## 2. Đã có

| Mốc | Làm gì | Chi tiết |
|---|---|---|
| **A0** (không mô hình) | Giải thích lỗi trong Problems; sửa một tên khi có bằng chứng rõ | Lệnh LaTeX chưa định nghĩa có `l.<n>` và tên gần đúng; tên Typst gần đúng. Lệnh `diagnostic.explain`, áp dụng qua `editor.replace` |
| **A1** | **Ask AI…** giải thích lỗi | Gửi tên file tương đối, dòng, thông điệp, dòng nguồn + ngữ cảnh có giới hạn. Chỉ văn bản, không có nút áp dụng |
| **A2** | **Fix grammar**, **Make concise** cho vùng chọn | ≤ 4.000 ký tự; so khớp cục bộ số, công thức, citation, label được hỗ trợ, gồm span môi trường math literal đúng và thứ tự; khác là không cho Apply |
| **A5** | **AI multi-file edit…** (menu Edit / command palette) | Chọn tối đa 8 tệp nguồn LaTeX/Typst, nhập yêu cầu, xem đúng request, nhận kế hoạch JSON, kiểm tra từng thay đổi với snapshot đã gửi, xem diff từng thay đổi, chỉ áp dụng thay đổi được chọn thành một transaction có Undo; không tự lưu hay build |

**Bổ sung bảo vệ môi trường math A2 (24/12/2026, R2):** bộ phân tích vùng chọn
bảo vệ toàn bộ span môi trường literal, kể cả begin/end, nội dung UTF-8 chính xác
và thứ tự của các môi trường được hỗ trợ: `equation`, `align`, `math`, `displaymath`,
`eqnarray`, `gather`, `multline`, `flalign`, `alignat` và các tên đó có đúng một dấu
`*` ở cuối. Bảo vệ chữ viết này không khẳng định class TeX định nghĩa nó. Khoảng
trắng/comment literal trước tên trong ngoặc nhọn nằm trong byte được bảo vệ.
Không suy ra end trong math từ lệnh escape hay comment; giữ cấu trúc con cân bằng,
từ chối marker bảo vệ thiếu, không khớp, mơ hồ hoặc end không có begin trước
khi gửi/áp dụng. Quét marker lexical độc lập yêu cầu mọi span hỗ trợ được scan
token nhận đúng; dấu dollar trong comment, marker escape/hỏng hoặc token inline/
citation chồng lấn không thể che môi trường cần bảo vệ. Đoạn chọn trộn môi trường
này với `\verb`/`\verb*` literal active hoặc begin/end dạng verbatim đã biết bị từ
chối thận trọng ngay cả khi có vẻ tách rời, không đoán ranh giới riêng của package
hay cho chuyển byte math y hệt vào nội dung trơ. Giữ so khớp token inline math, số,
citation/tham chiếu/label và Typst hiện có. Scan độc lập cho ví dụ `\begin`/`\end`
trần không có đối số ngoặc nhọn trong comment dòng đã xác minh hoặc vùng `\verb`/
`\verb*` cùng dòng đóng rõ bằng dấu câu (ví dụ `\verb|\end|`). Vẫn kiểm các byte
này: marker active bị thiếu, marker có ngoặc hỏng hoặc math hỗ trợ vẫn bị từ chối.
Dấu `%` literal trong vùng không thể làm code sau đó thành comment. Ngữ cảnh
verbatim inline/block mơ hồ không cho ngoại lệ marker trần. Preview, Check và Apply dùng cùng bộ phân tích local xác định;
giữ template request chính xác, preview/Send chủ động, kiểm tra vùng chọn cũ,
Apply chỉ buffer chưa lưu, Undo và hành vi provider. Check từ chối replacement vượt
trần Apply range 12.000 ký tự hiện có trước khi phân tích token; không thêm giới hạn.
Thêm regression parser và Session API local cho marker bị nuốt, đổi math active
sang verbatim và ví dụ marker trần trơ bình thường, không gọi mô hình/mạng.
Local `cargo test --workspace --lib --locked --offline -j1 rewrite -- --test-threads=1`
qua 19/19 (engine 15, gồm 10 regression mới, và UI 4 test cũ cho preview request,
hành động vùng chọn, chặn Apply và suggestion). Clippy strict workspace all-target
qua. Sau đó [PR58](https://github.com/pho-suite/typeset/pull/58) đã merge: head cuối
được reviewer độc lập duyệt `43c4466e4ae3a8722dd139b17ba8dfcbb440241f`, full gate 937 đạt/0 lỗi/12 ignore
(engine 372/372 đạt, project 36 đạt/1 ignore, UI 421 đạt/9 ignore), cả hai CI SUCCESS. Đây là bằng chứng tổng hợp
local, không phải QA native hay provider.

Giới hạn: đây là heuristic lexical trên đoạn được chọn, không là trình thông dịch
TeX, khai triển macro, ngữ cảnh cả tài liệu hay bảo đảm tương đương ngữ nghĩa.
Vùng chọn nằm hoàn toàn trong môi trường math mà không chứa marker nào, hoặc vùng
chọn có ngữ cảnh nằm ngoài ranh giới, có thể chưa qua guard môi trường này; các
lệnh tham chiếu khác như `\vref`,
`\nameref` vẫn là lỗ hổng riêng. Chỉ phạm vi token hỗ trợ/giới hạn kích thước
hiện có; không mở rộng năng lực AI hay tự Send/Apply. Sửa theo phạm vi đã qua gate đầy đủ
và review độc lập ở trên; mở rộng AI cần duyệt riêng và test.

**Provider** (Edit → AI Settings…): Anthropic, OpenAI, Google Gemini, endpoint tương thích OpenAI
(OpenRouter, Groq, Together, Ollama, LM Studio, vLLM…). Khoá: `ANTHROPIC_API_KEY`,
`OPENAI_API_KEY`, `GEMINI_API_KEY`/`GOOGLE_API_KEY`, `OPENAI_COMPATIBLE_API_KEY`/`AI_API_KEY`. Base
URL tương thích kết thúc bằng `/v1`; `http` chỉ cho localhost. Request đi qua `curl` cục bộ; phản
hồi ≤ 8.000 ký tự.

## 3. Sau này

| Mốc | Phạm vi nhỏ nhất | Điều kiện |
|---|---|---|
| A3 — Tài liệu có nguồn | Gợi ý citation từ `.bib` cục bộ, rồi Zotero/Crossref; mô hình chỉ xếp hạng kết quả có thật | Không tự chèn citation; hiện bằng chứng |
| A4 — Bảng và công thức | CSV → bảng bằng quy tắc xác định; công thức từ mô tả, xem trước trước khi chèn | Kiểm tra số liệu và cú pháp |

Không làm: chat đọc cả project khi người dùng không chọn tệp, AI chạy lệnh, tự tra web,
autocomplete AI khi gõ.

## 4. Kiểm tra trước khi mở rộng

Mặc định không có request mạng; huỷ và đổi project an toàn; từ chối bản sửa cũ/ngoài vùng/quá
lớn; Undo đúng; không build hay lưu ngầm. Đánh giá chất lượng chỉ trên tài liệu mẫu tự tạo. Khi pin
được `craft-ai-core`, chuyển adapter sang lớp AI dùng chung (`craft-ai-core`, xem [LIBRARIES.vi.md](LIBRARIES.vi.md)).

[FP6 xem trước / gửi theo phạm vi (R2)](FP6-AI-PREVIEW-GRANT.vi.md) gắn mô tả HTTP không bí mật và một credential đã xác minh vào grant phiên dùng một lần. Binding Apply A5 vẫn là phần riêng.
