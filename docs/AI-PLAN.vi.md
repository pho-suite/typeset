# AI trong PHO Typeset

**English:** [AI-PLAN.en.md](AI-PLAN.en.md)

**Cập nhật:** 2026-12-18. Ranh giới và trạng thái của tính năng AI. PHO Typeset dùng đầy đủ mà
không cần AI; mọi phần AI **tắt mặc định**.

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
| **A2** | **Fix grammar**, **Make concise** cho vùng chọn | ≤ 4.000 ký tự; so khớp cục bộ số, công thức, citation, label; khác là không cho Apply |
| **A5** | **AI multi-file edit…** (menu Edit / command palette) | Chọn tối đa 8 tệp nguồn LaTeX/Typst, nhập yêu cầu, xem đúng request, nhận kế hoạch JSON, kiểm tra từng thay đổi với snapshot đã gửi, xem diff từng thay đổi, chỉ áp dụng thay đổi được chọn thành một transaction có Undo; không tự lưu hay build |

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
