# Sản phẩm PHO Typeset

**English:** [PRODUCT.en.md](PRODUCT.en.md)

**Cập nhật:** 2026-12-27. **Trạng thái:** prototype cá nhân, chạy được, có test. File này nói
PHO Typeset *là gì*, *làm được gì hôm nay* và *cố ý không làm gì*. Kế hoạch giao diện ở
[UI-PLAN.vi.md](UI-PLAN.vi.md); kiến trúc ở [ARCHITECTURE.vi.md](ARCHITECTURE.vi.md).

## 1. Định vị

Trình soạn LaTeX và Typst **chạy trên máy, một người dùng**, trải nghiệm gần Overleaf nhưng:

- project là một thư mục trên đĩa; không cần tài khoản, không upload;
- build bằng TeX Live / MiKTeX / MacTeX hoặc `typst` **đã cài sẵn**, chạy như process ngoài; máy
  thiếu thì **Help → Install compilers…** (hoặc `pho-typeset-cli setup`) tải Typst hoặc TinyTeX
  chính thức vào thư mục người dùng sau khi xác nhận ([TOOLCHAIN-SETUP.vi.md](TOOLCHAIN-SETUP.vi.md));
- app Rust native (egui fork + `craft-ui`), giao diện theo nguyên tắc PHO.

**Ngoài phạm vi (đã chốt):** cộng tác realtime, cloud/lịch sử dùng chung, tự động theo dõi mọi phím
  gõ, đóng gói hay link trình biên dịch TeX/Typst, TexLab.

**Chế độ soạn thảo (cập nhật 2026-12-24):** chỉ còn **Code | Visual**; Visual dùng cách sửa rich-text
ngữ nghĩa trước đây gọi là WYSIWYG. Visual sửa chính mã nguồn và vẽ định dạng cả dòng có con trỏ,
ánh xạ di chuyển con trỏ, gõ, Paste, IME preedit/commit/delete-surrounding,
Backspace/Delete, Enter, Copy/Cut và vùng chọn nhiều dòng trên các dòng ngữ nghĩa qua ký tự hiển
thị nhưng giữ nguyên markup ẩn; dòng chỉ có markup cấu trúc được ẩn và con trỏ bỏ qua, khối gập
vẫn hiển thị chỉ đọc và ẩn mã nguồn (thanh preamble vẫn là disclosure rõ ràng để mở mã nguồn
preamble), còn `\maketitle` được vẽ thành khối tiêu đề/tác giả/ngày sinh ra với con trỏ ở cuối
dòng, sửa trên đó giữ nguyên lệnh. Không có mô hình tài liệu riêng, không dựng trang như TeX
(xem UI-PLAN, phase V). Trong Visual, thao tác Bullet list/Numbered list trên toolbar tạo, đổi
và bỏ list đơn giản theo ngữ nghĩa (môi trường `itemize`/`enumerate` hoặc marker `-`/`+` của
Typst); menu Format mục Center/Flush left/Flush right tạo, đổi hoặc bỏ wrapper
`center`/`flushleft`/`flushright` (chỉ LaTeX), giữ nguyên list/fold/vùng chọn phức tạp. Khai báo
`\centering` và cấu trúc figure/table phức tạp hoặc không hỗ trợ vẫn cần Code; thao tác Visual có kiểm cho cấu trúc đơn giản được liệt kê ở §3. Thiết lập và snapshot cũ lưu Visual hoặc WYSIWYG đều mở thành Visual; Code vẫn là mặc định.

## 2. Hai màn hình

1. **Dashboard** — danh sách project (tìm, sắp xếp, thêm/gỡ thẻ màu), Recent (lần mở cuối),
   Favorites, Templates, Workspace, Archive, Trash; tạo project LaTeX/Typst, mở thư mục, mở sample. Templates có 8 mẫu (article, report, letter,
   book, Beamer slides, Typst note/report/letter), có xem trước. Registry chỉ là metadata:
   archive/trash/xoá khỏi danh sách không bao giờ xoá file.
2. **Editor** — rail trái, side panel (cây file + outline, tìm trong project, bibliography), tab
   file, toolbar định dạng, editor Code hoặc Visual, pane PDF, status bar.
   Kéo đường chia để chỉnh độ rộng; kéo sát mép hoặc nhấp đúp để thu gọn thanh bên hay PDF.
   Kéo từ mép hoặc nhấp đúp lần nữa để mở lại. Kéo đường ngang để chia vùng tệp và dàn ý.
   `Ctrl/⌘+Shift+M` bật/tắt chế độ tập trung mà không đổi bố cục đã lưu. Dùng **Bố cục → Đặt lại bố cục**
   để chia đều vùng soạn thảo và PDF. Menu thu phóng nhận 25–400%, vừa chiều rộng, chiều cao hoặc cả trang.

## 3. Tính năng đã có

Bổ sung đã merge: Regex Find có giới hạn; Copy project từ source đã lưu; Visual có thao tác ô bảng đơn giản, caption hình hiện có, đổi hình/công thức đơn giản với guard và Undo (phần phức tạp dùng Code); AI Preview Send consent một lần và A5 Apply/Undo đã review; Presenter gắn vòng đời PDF đã nhận. Biên dịch ngoài staging mới, Save/thao tác source đã biết retire request cũ và danh tính artifact PDF/SyncTeX có kiểm tra; ưu tiên raster trang thấy, giữ texture đúng scale cùng generation. ZIP mới trong project được phép, điểm đến trong project đã có bị từ chối; ngoài project không đổi. Không tuyên bố tăng tốc compiler.

| Nhóm | Có gì | Giới hạn đã biết |
|---|---|---|
| Project | Phát hiện file main (`pho-typeset.toml` → `--main` → `main.tex`/`main.typ` → duy nhất); tạo/đổi tên/xoá/nhập file; kéo thả file vào; đổi tên project; tải mã nguồn `.zip` (bỏ output build); tuỳ chọn ghim `typst-version`/`tex-version` trong `pho-typeset.toml` được kiểm trước khi build | Một instance app (registry có khoá); tối đa 16 tab dự án mỗi cửa sổ |
| Soạn thảo | Tô màu LaTeX/Typst, số dòng, tab, outline toàn project, breadcrumbs, đi tới định nghĩa (`F12`), gợi ý lệnh/môi trường/citation/label/file, xem trước công thức khi rê chuột, snippet Insert, bảng ký hiệu toán, toolbar định dạng (`Ctrl+B`, `Ctrl+I`), bảng lệnh `Ctrl+K`, phím Vim cho editor Code (Normal/Insert/Visual, thanh ghi, macro, tìm `/` `?`; View → Vim keys, `--vim` hoặc `TYPESETCRAFT_VIM`), chế độ Visual: sửa nguồn tại chỗ, tiêu đề/danh sách/tham chiếu định dạng, Visual sửa dòng có con trỏ và vùng chọn nhiều dòng trên dòng ngữ nghĩa qua ký tự hiển thị và giữ markup ẩn, IME và Copy/Cut dùng chữ hiển thị, preamble/công thức/bảng/hình gập thành khối (công thức dựng bằng TeX sau khi cho phép biên dịch; hình PNG/JPEG/PDF); Insert → Figure/Table/Equation designer dựng mã LaTeX/Typst cho hình, bảng (booktabs, dán CSV/TSV) và công thức (có xem trước TeX) | File 5.000 dòng: gõ ~3,5 ms/frame (median), p95 ~5 ms, chưa đạt ngân sách 4 ms (UI-PLAN P2b) |
| Tìm kiếm | Find/Replace trong file (`Ctrl+F`, `Ctrl+Shift+F`), tìm trong project (`Ctrl+Shift+G`) dùng cả buffer chưa lưu, Phân biệt hoa/thường (Aa, mặc định bật), Nguyên từ (mặc định tắt), số kết quả trả về theo tệp và điều hướng bàn phím; replace toàn project có xem trước/xác nhận (Regex Find có giới hạn, Replace qua xem trước/xác nhận riêng) | ≤ 500 kết quả / 64 MiB; ngân sách biên dịch mẫu 10 MiB; không bỏ dấu hay chuẩn hoá Unicode |
| Lưu và an toàn dữ liệu | Autosave 1,5 s (tắt được), ghi atomic, từ chối ghi đè khi file trên đĩa đã đổi, bản nháp khôi phục sau crash, lịch sử snapshot đầy đủ có giới hạn (≤ 50 snapshot không nhãn; snapshot có nhãn không bị dọn) lọc nhãn, diff hai bản chụp bất kỳ hoặc mã nguồn hiện tại đã kiểm tra, bản sao được kiểm tra trước khi khôi phục; báo tiến độ từng tệp khi khôi phục dừng giữa chừng | Sửa sau checkpoint cuối không khôi phục được; snapshot cũ không chứng minh tính đầy đủ tại thời điểm chụp |
| Biên dịch | `Ctrl+Enter`; `latexmk`/pdfLaTeX/XeLaTeX/LuaLaTeX, `typst` ≥ 0.8; chạy nền, dừng được; giữ PDF tốt gần nhất; biên dịch khi lưu (tuỳ chọn); phải xác nhận tin cậy project trước lần biên dịch đầu; `-shell-escape` tắt trừ khi project tin cậy và bật; log thô tìm được; chế độ nháp (Compile ▾ → Draft mode (skip images), `\PassOptionsToPackage{draft}{graphicx}` cho latexmk); retex thử nghiệm opt-in trên Unix và hiển thị trạng thái sandbox | Typst có thể tải package qua mạng; retex không có trên Windows; chế độ nháp chỉ có tác dụng với latexmk |
| Trình chiếu | View → Present mở cửa sổ toàn màn hình riêng cho PDF hiện tại (editor vẫn ở cửa sổ chính); mũi tên/PageUp/PageDown/Space đổi trang, Home/End tới đầu/cuối, Esc thoát; với Beamer đọc `\note{…}` của frame qua SyncTeX và hiện số overlay (ví dụ 2/4) khi trang có nhiều overlay | Cần PDF đã biên dịch; chú thích/overlay cần SyncTeX LaTeX |
| Problems & Submission check | Log TeX/BibTeX/Typst thành lỗi/cảnh báo bấm được; giải thích cục bộ, sửa một dòng khi chắc chắn; preflight kiểm tra citation/ref/hình, grammar cục bộ và metadata/font PDF | Phân tích log theo heuristics; grammar chỉ bắt mẫu phổ biến |
| PDF | Render bằng `craft-pdf`/hayro, nét 1:1 pixel; zoom, fit width, trang, thumbnails, đảo màu, tìm chữ, chọn chữ qua nhiều trang bằng chuột hoặc bàn phím và copy, xuất bản sao; chú thích vùng PDF kèm ghi chú, lưu theo dự án; SyncTeX xuôi/ngược (LaTeX); chữ từng dòng cho trình đọc màn hình; kiểm tra PDF/A-2b/2u/3b/1b & PDF/UA-1 theo luật (không phải chứng nhận) | PDF không có lớp chữ thì không tìm hay đọc được |
| Bibliography | Đọc `.bib`, kiểm tra trùng/thiếu trường, sửa title/author/year/venue, chèn `\cite`; tìm tài liệu trên OpenAlex/DBLP/arXiv; nhập DOI (Crossref), Zotero (localhost), RIS/CSL-JSON | Không có API Mendeley |
| Chính tả | Qua `aspell` cục bộ (tuỳ chọn), từ điển người dùng | Grammar nâng cao chưa có (chỉ mẫu preflight cục bộ); ≤ 1 MiB |
| AI (tắt mặc định) | Giải thích lỗi; sửa ngữ pháp/viết gọn vùng chọn; chỉnh sửa nhiều tệp nguồn được chọn với duyệt diff từng thay đổi và Undo; preview đúng nội dung và consent Send một lần; A5 Apply/Undo theo proposal đã review; tab Trợ lý AI ở thanh trái hỗ trợ viết LaTeX với tệp `.tex` được chọn rõ ràng, nhà cung cấp/model và lịch sử cục bộ của yêu cầu đã gửi/tóm tắt đã kiểm tra | Mỗi yêu cầu độc lập, không gửi lượt trước; lịch sử có giới hạn trong bộ nhớ, xóa khi thay/đóng dự án. Xem [AI-PLAN.vi.md](AI-PLAN.vi.md) |
| Khác | Đếm từ (tệp đang mở; với LaTeX, đếm văn bản tường minh, tiêu đề và toán bằng phân tích từ vựng, không khai triển macro; giữ nguyên các số liệu ký tự nguồn và dòng có nội dung; Typst đếm markup tường minh, dấu nháy trong văn bản, khối nội dung liền kề được hỗ trợ và phương trình đầy đủ, bỏ qua mã/metadata/nhãn/tham chiếu/raw code và chú thích lồng nhau, không thực thi mã (32 mức lồng, thận trọng với nguồn chưa hoàn chỉnh); Nguồn dự án LaTeX theo input/include tường minh từ tệp chính đã kiểm tra, tính mỗi tệp nguồn liên kết một lần với bộ đệm chưa lưu được ưu tiên, báo số liệu từng tệp, liên kết trùng/vòng lặp, bỏ qua và giới hạn 256 tệp/16 MiB/4096 liên kết/128 chi tiết; không tìm nguồn hệ thống, không đánh giá macro hay điều kiện; Các mục LaTeX báo vùng tiêu đề tường minh theo thứ tự trong tệp đang mở (gồm từ trong tiêu đề, vùng trước tiêu đề đầu tiên, tổng từ/tiêu đề/toán cộng đúng, tối đa 512 tiêu đề chi tiết và phần còn lại tính gộp, tên tối đa 160 ký tự; không suy diễn phân cấp liên tệp); Các mục Typst dùng cùng báo cáo cộng đúng theo thứ tự và giới hạn từ bộ phân tích markup hiện có, cấp tiêu đề = tường minh và nội dung heading được hỗ trợ (không suy diễn cấp khi phải thực thi mã), gồm vùng nguồn tuyệt đối trong nội dung tường minh lồng nhau; Nguồn dự án Typst dùng cùng giới hạn và đồ thị tệp duy nhất cho include tường minh cấp cao nhất (đường dẫn .typ chính xác trong danh mục, tương đối với nguồn hoặc dấu gạch chéo gốc dự án; không theo import, mã lồng/thực thi hay đường dẫn động/package)); panel Góp ý bên cạnh nguồn (tệp này/toàn dự án, đã/chưa xử lý, đoạn trích và diff, đi tới nguồn có kiểm tra, Chấp nhận/Từ chối cục bộ với Lưu rõ ràng và Undo theo giao dịch); hộp thoại Bình luận hiện có (reply, suggestion, export/import); chế độ đề xuất từ vùng chọn hoặc kết quả AI với diff trực tiếp và Chấp nhận/Bỏ; Git cục bộ (status/diff/commit/branch/fetch/push/xoá remote branch có xác nhận); xem trạng thái/check PR/MR GitHub/GitLab (chỉ đọc) qua CLI `gh`/`glab` đã cài sau khi hiện lệnh; MCP server stdio; thư viện template; cài đặt (Editor, Compiler, Appearance, Spelling, AI), sáng/tối, tiếng Anh + tiếng Việt | Một số chuỗi phụ hiếm chưa dịch sẽ hiện tiếng Anh |
| CLI | `pho-typeset-cli build|retex|diagnose|bib|mcp|setup|version … [--json]` dùng chung engine; Ctrl+C dừng build cùng tiến trình TeX (mã 130), `--timeout SECONDS` (mã 124) | retex thử nghiệm Unix-only |

Kiểm tra citation/ref trước nộp bài và đếm citation nhận các lệnh LaTeX,
natbib/biblatex/cleveref có khóa tường minh được hỗ trợ: danh sách nhiều dòng, hai đầu
tham chiếu phạm vi đơn giản, và lồng trực tiếp trong các lệnh văn bản đã biết. Báo đúng
dòng của từng khóa; comment, ký hiệu escape, math/verbatim ẩn, wildcard `\nocite{*}`,
lệnh cấu hình và thân macro không được hỗ trợ không cung cấp khóa citation tường minh.
Giới hạn quét 16 KiB mỗi lệnh, 32 cấp nhóm; không mở rộng macro, không phải parser TeX
đầy đủ hay chứng nhận bài nộp. Đổi khóa citation yêu cầu dự án chỉ có LaTeX (từ chối nguồn Typst và thiếu/trùng định nghĩa bibliography) và dùng đúng vị trí khóa LaTeX tường minh hỗ trợ (không sửa macro/Typst/metadata .bib). Giới hạn 512 đường dẫn nguồn và tổng văn bản đĩa/bộ đệm đã kiểm tra và đầu ra thay đổi đều 64 MiB (kiểm tra giới hạn từng tệp trước mở rộng); lỗi đọc, xung đột, cùng định danh tệp, bản nháp khôi phục chưa xử lý hoặc bibliography không hợp lệ/trùng sẽ từ chối. Xem trước cấp token dùng một lần gắn với nội dung và dự án; apply phải truyền token, kiểm tra lại định danh tệp và dữ liệu trước khi mở tab, chỉ sửa buffer và Undo nguyên tử. API/MCP bắt buộc preview rồi truyền token vào apply.
Lệnh includegraphics tường minh của LaTeX (hỗ trợ dấu sao, đối số nhiều dòng) báo
cảnh báo ở dòng tên tệp, chỉ dựa vào tệp dự án đã quét tương đối với thư mục gốc
và các đuôi ảnh phổ biến. Đường dẫn ra ngoài gốc bị báo mà không dò máy chủ.
Với tệp LaTeX gốc biên dịch độc lập đã kiểm tra, một khai báo trực tiếp ở preamble
`\graphicspath{{figures/}{plots/}}` cung cấp thêm thư mục cho tên hình tường minh
trong phần thân của chính tệp đó (tối đa 32 thư mục cục bộ, 1 KiB mỗi thư mục và
16 KiB mỗi khai báo; cần snapshot nguồn đã kiểm tra). Khai báo lặp/lồng/động,
điều kiện, đường dẫn đi lên/tuyệt đối, include/import và quy tắc tìm hình riêng
không cung cấp thêm bằng chứng thư mục; cảnh báo tường minh cũ vẫn giữ nguyên.
Không tìm trên máy chủ, đánh giá macro hay suy diễn kết quả biên dịch.
Số đếm trích dẫn chỉ quét nguồn TeX/Typst, không quét nội dung metadata .bib đang mở.
Bảng thư mục tham khảo báo khi tìm thấy nocite wildcard của LaTeX, biểu thức trích dẫn
không hỗ trợ hoặc tệp nguồn không đọc được. Số đếm tường minh không chứng minh
mục cụ thể đã dùng hay chưa dùng trong bản biên dịch.
Chèn trích dẫn LaTeX chỉ dùng với tệp TeX đang mở đã kiểm tra. Bộ chọn giữ đúng đích
nguồn/vị trí con trỏ, phiên bản và định danh tệp/phiên mở; đích cũ hoặc khóa tham khảo
không hợp lệ, thiếu hay trùng bị từ chối (128 đường dẫn bibliography đã kiểm tra / tổng 16 MiB văn bản; chấp nhận macro chuẩn và trường phụ thuộc mà không đánh giá). Không xóa văn bản đang chọn; con trỏ tiến sau
trích dẫn tường minh vừa chèn; không ghi đĩa.
Với tham chiếu nhãn LaTeX tường minh được hỗ trợ, Go to Definition (F12) đến đúng
khóa tường minh duy nhất trong nguồn TeX đã kiểm tra, kể cả định nghĩa nhiều dòng và
bộ đệm chưa lưu. Chú thích, verbatim và thân macro ẩn không cung cấp định nghĩa;
nguồn trùng, không đọc được, vượt giới hạn (512 nguồn / 64 MiB văn bản), xung đột,
danh sách nguồn thay đổi hoặc bản nháp chưa khôi phục đều không có đích. Trích dẫn LaTeX còn thiếu không chuyển nhầm sang nhãn tài liệu.
Gợi ý trích dẫn và tham chiếu LaTeX/BibLaTeX tường minh hỗ trợ dấu sao, chú thích
tùy chọn và nhiều dòng, giữ nguyên khóa liền kề và nguồn UTF-8. F12 dùng lời gọi tường
minh hợp lệ, không điều hướng từ chú thích hay verbatim; các luồng khác giữ riêng. Khóa tài liệu
tham khảo phải duy nhất trong nguồn BibTeX đã kiểm tra; thiếu, lỗi, xung đột hay trùng
đều không có đích.
Gợi ý nhãn LaTeX chỉ dùng định nghĩa tường minh từ nguồn TeX đã kiểm tra; mỗi bộ đệm
đang mở thay thế mục nguồn đã lưu đệm của chính nó. Chú thích, verbatim và thân macro
ẩn không tạo gợi ý. Tệp chưa mở được cập nhật khi làm mới chỉ mục; khung trình soạn
thảo không đổi không đọc lại đĩa hay phân tích lại văn bản đang mở. Tệp TeX mới được mở
trong dự án đã kiểm tra chỉ đóng góp khi đang mở và dữ liệu gốc đã xác minh.
Tìm tham chiếu với khóa LaTeX tường minh được hỗ trợ hoạt động cùng trình biên dịch
ngoài mà không cần Retex. Báo vị trí nguồn đã kiểm tra, tách nhãn và trích dẫn, bao gồm
định nghĩa tường minh khi yêu cầu, báo định nghĩa trùng và kết quả không đầy đủ hay bị
giới hạn (500 dòng). Đây không phải mở rộng macro hay chứng minh liên kết sau biên dịch.
Đích có dữ liệu nguồn/phiên bản thay đổi bị từ chối trước khi điều hướng; không ghi nguồn.
Có thể bắt đầu tìm trích dẫn LaTeX từ đúng khóa duy nhất của mục đã phân tích trong buffer `.bib`
đã kiểm tra, kể cả sửa chưa lưu. Nội dung trường không phải khóa; định nghĩa trùng hoặc nguồn
không đầy đủ/không hợp lệ tạm không cho điều hướng. Chỉ liệt kê trích dẫn LaTeX tường minh
(không gồm Typst hay metadata); có thể chọn kèm định nghĩa hoặc chỉ vị trí sử dụng.
SyncTeX đi tới PDF giữ nguyên dòng nguồn/trang đã chọn và ưu tiên vị trí văn bản thực
đầu tiên nếu có, thay cho lề hộp dòng; mục chỉ có hộp vẫn giữ nguyên đích cũ.
Khi TeX in đường dẫn nguồn đầy đủ có dấu cách, chẩn đoán giữ đúng đường dẫn đó;
không suy đoán hay dò máy chủ với đoạn không rõ ràng.
Dòng của cảnh báo LaTeX chỉ lấy từ chính bản ghi đó; cảnh báo không có dòng không
vay dòng của cảnh báo kế bên, và phần tiếp nối MessageBreak giữ dòng nguồn thực tế.
Chẩn đoán biên dịch phân biệt nhật ký Biber thực với BibTeX và giữ nguyên nguyên nhân
WARN, ERROR, FATAL của Biber. Vị trí tạm trong tệp dữ liệu đã chuyển đổi của Biber chỉ
hiển thị dạng văn bản, không tạo liên kết sai đến nguồn trong trình soạn thảo.
Với nguồn LaTeX gốc biên dịch đã kiểm tra có các tệp tài liệu tham khảo cục bộ khai báo trực tiếp,
Kiểm tra bài nộp lưu ý trích dẫn tường minh có khóa duy nhất chỉ nằm trong tệp tài liệu tham khảo khác.
Bỏ lưu ý nếu đường dẫn, include, phạm vi tài liệu tham khảo không được hỗ trợ hoặc nguồn đã kiểm tra
không hợp lệ/cũ. Đây là bằng chứng nguồn trực tiếp, không phải kết quả phân giải của trình biên dịch;
kiểm tra khóa toàn dự án và khóa trùng dùng chung ảnh chụp tệp tài liệu tham khảo đã kiểm tra mới nhất
(chỉ đọc, kể cả sửa chưa lưu), không thay đổi bộ nhớ đệm trình soạn thảo. Nếu danh mục cũ,
buffer xung đột, nguồn không đọc được/không hợp lệ, bản nháp đang chờ hoặc vượt giới hạn kiểm tra
(512 tệp, 64 MiB nguồn và 100.000 mục), báo chưa hoàn tất thay vì kết luận khóa thiếu/trùng;
các kiểm tra nguồn khác vẫn chạy. Không tự thêm đường dẫn mới vào dự án.
Gợi ý khóa trích dẫn LaTeX tường minh dùng bằng chứng mới đã kiểm tra cho khóa hợp lệ, duy nhất.
Popup không đổi dùng lại ảnh chụp đúng nguồn/vị trí con trỏ thay vì đọc đĩa mỗi frame; chọn gợi ý
kiểm tra lại, từ chối khóa cũ và làm mới yêu cầu mà không sửa buffer. Các gợi ý khác giữ nguyên.
Kiểm tra bài nộp cũng báo mọi vị trí khóa trích dẫn trùng trong các tệp thư mục tài liệu
tham khảo được quét, kể cả bộ đệm chưa lưu, với đường dẫn tương đối và dòng bắt đầu mục.
Đây là cảnh báo nguồn, không khẳng định các thư mục tham khảo thay thế được nạp cùng lúc;
DOI trùng không tự gây cảnh báo này. Không sửa nguồn.
Kiểm tra bài nộp cũng theo dõi vị trí định nghĩa nhãn tường minh được hỗ trợ riêng cho
LaTeX và Typst; comment/verbatim/raw và giá trị nhãn trong code Typst không tạo nhãn, vẫn
nhận nhãn LaTeX trong môi trường toán/công thức hiển thị được hỗ trợ. Mỗi định nghĩa lặp được báo ở dòng nguồn như một lưu ý, không
khẳng định compiler sẽ báo trùng (tài liệu thay thế hoặc điều kiện thực thi có thể khác).
Chỉ mục completion/hover/ghi toàn cục vẫn giữ nguyên.
Các lời gọi Typst tường minh trực tiếp `#cite(<key>)`, `#cite(label("a/b"))` với
chuỗi nguyên văn không escape, và `#ref(<key>)` được kiểm tra tại dòng của khóa.
Citation cần khóa thư mục tham khảo; ref thông thường có thể là khóa thư mục
tham khảo hoặc nhãn tài liệu; `form: "page"` tường minh cần nhãn tài liệu.
Cú pháp `@key` theo quy tắc khóa tường minh Typst v0.15.1: ký tự tiếp nối XID
Unicode (kể cả dấu kết hợp), gạch dưới/gạch ngang, dấu chấm/hai chấm ở giữa;
bỏ dấu chấm/hai chấm cuối chỉ với cú pháp `@key`. Nhãn góc giữ dấu câu tường
minh, giữ nguyên từng byte khóa, không chuẩn hóa Unicode. Số lần sử dụng citation (chỉ đọc) tính các ref/cite thông
thường có khả năng tham chiếu thư mục, không tính ref chỉ tới số trang. Không
đánh giá đối số động, code chưa biết, lời gọi lồng hay quy tắc set/show.
Lưu ý về tệp phụ thuộc Typst hỗ trợ chuỗi nguyên văn trực tiếp trong
`#image(...)`, `#figure(image(...), ...)`, `#include`/`#import`, và
`#bibliography` với một tệp hoặc mảng hoàn toàn tường minh. Chuẩn hóa đường
dẫn theo tệp nguồn hoặc gốc dự án nếu bắt đầu bằng dấu gạch chéo. Chỉ đối
chiếu danh sách tệp dự án đã kiểm tra, báo tệp không có trong danh sách hoặc
đường dẫn vượt gốc ở dòng chuỗi. Luồng làm mới dự án hiện có cập nhật danh
sách. Không dò hệ thống tệp máy, phân giải package, đánh giá đường dẫn động,
đọc khóa bibliography YAML hay chứng minh biên dịch thành công; bỏ qua đường
dẫn escape, tính toán, từ xa/package hoặc lời gọi lồng chưa được hỗ trợ.
Lưu ý tệp phụ thuộc LaTeX hỗ trợ đối số ngoặc nhọn trực tiếp của `\input`,
`\include`, danh sách `\bibliography` và `\addbibresource` với tùy chọn
cục bộ đơn giản. Dùng thư mục gốc dự án là thư mục làm việc của compiler PHO
(không phải thư mục tệp con), tên chính xác hoặc đuôi mặc định `.tex` cho input
không đuôi, `.tex` cho include, `.bib` cho bibliography và tên đầy đủ cho
addbibresource. Cùng đối chiếu danh sách tệp đã kiểm tra; không dò TeX/Kpathsea,
class/package hệ thống, đánh giá macro/điều kiện/includeonly hay hệ thống tệp
máy. Bỏ qua đường dẫn tuyệt đối, từ xa, glob và động chưa hỗ trợ. Kiểm tra
hình LaTeX hiện có không đổi.

## 4. Chưa có (có thể làm sau)

- Matrix đầy đủ tính đúng đắn và thời gian tài liệu 100/200/300 trang, capture FAC0 mới thực tế và hiển thị native **NOT_RUN**. Giữ biên dịch ngoài sạch; chưa có cache incremental runtime đã xác minh, backend chạy lâu dài mới hay preview chỉ trang hiện tại.
- Markdown/HTML/DOCX Export đã loại khỏi roadmap, không phải hoãn. Giữ PDF, ZIP và Presenter toàn màn hình. Viewer PDF native phụ và đề xuất AI A3/A4 cần quyết định riêng.
- Trạng thái/evidence đã merge: [chỉ mục roadmap](ROADMAP-STATUS.vi.md).

- **Acceptance native thanh tiêu đề tích hợp (roadmap R1):** đã triển khai và test
  headless tập trung, gồm nút Linux/Windows bên phải Layout (và hàng trên Dashboard),
  kéo/double-click vùng trống, command resize và Quit có bảo vệ. Traffic light
  macOS native giữ bên trái; desktop không hỗ trợ hoặc tùy chọn Dùng thanh tiêu đề
  hệ thống giữ decoration native. Còn cần QA native window manager kéo/resize/snap,
  bàn phím/trợ năng và màn hình/DPI ([UI-PLAN.vi.md, §10.14](UI-PLAN.vi.md)).

- Template gallery lớn hơn.
- Chính tả bằng `craft-proof` thay `aspell`; AI qua lớp AI dùng chung (`craft-ai-core`).
- In ấn nâng cao.

## 5. Tiêu chí chất lượng

CI/evidence synthetic không thay thế nghiệm thu native hoặc đo tốc độ compiler thực tế.

- Không mất dữ liệu: mọi thao tác ghi đều atomic; không thao tác UI nào xoá file người dùng mà
  không xác nhận.
- Mọi control dùng được bằng bàn phím và có tên AccessKit; hai theme đạt contrast (test).
- Không gửi gì ra mạng nếu người dùng chưa xem và bấm gửi.
- Hiệu năng theo ngân sách ở [UI-PLAN.vi.md](UI-PLAN.vi.md) §5.
