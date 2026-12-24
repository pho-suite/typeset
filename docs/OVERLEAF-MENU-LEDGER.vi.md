# PHO Typeset: bảng ánh xạ đường vào menu M0

[English](OVERLEAF-MENU-LEDGER.en.md) · [Roadmap menu và tính năng](OVERLEAF-FEATURE-ROADMAP.vi.md) · [Roadmap giao diện](OVERLEAF-UX-ROADMAP.vi.md)

**Quyết định thiết kế, 24/12/2026 — chỉ kiểm kê/lên kế hoạch R0.** Đã đối chiếu mã nguồn tại
main `7402403a5b41c4ca3eef1863450077ab0593c5b6` (PR48) và ứng viên roadmap PR49
`e8fe44068d0ab20c87961ac39a29cb4d6a015fb2` (mã UI giống hệt).
Tài liệu không đổi hay xóa đường vào thực thi nào; cột cuối là vị trí đề xuất, không phải
tính năng đã giao hay đường thay thế đã kiểm chứng. Đối chiếu lại đúng ứng viên triển khai/rebase,
nhất là F03/F05/F07, trước khi bỏ đường vào cũ.
Không cấp quyền build, thay đổi quyền, gọi mạng, schema lưu trữ hay quyết định bảo mật mới.

**Trạng thái hiện tại:** [Chỉ mục roadmap](ROADMAP-STATUS.vi.md). M0 #54 đã merge chỉ kiểm kê. Sau mốc UI đã rà, F05 #50 Remove, caption History #51, worker PDF F07 #52, đo F03 #53, F04 #55 Trash mọi project đang mở và F01 #59 bằng chứng nguồn fail-closed đã merge. Predicate dòng/caption/PDF bên dưới cố ý mô tả SHA lịch sử; đối chiếu đúng code hiện tại (gồm mẫu nguồn đã kiểm F01 #59) trước thêm alias đã test hay bỏ đường cũ.

## 1. Cách đọc bảng

Tên file code trong tài liệu thuộc `crates/ui-egui/src/` tại SHA đã kiểm kê.
**A** = bật trên menu editor-root khi UI bao quanh cho phép; **P** = có project trong session;
**D** = có tài liệu active; **L** = project không phải Typst; **PDF** = cờ
`loaded_pdf.is_some()` tại mốc đối chiếu (không chứng minh đã decode các trang, đã xác minh
danh tính file hay build mới nhất). **C** = Ctrl trên Linux/Windows, Command trên macOS.
Điều kiện trong bảng là predicate thực của dòng menu, không thay thế kiểm tra handler:
ví dụ dòng hiện dù chưa có D vẫn có thể báo lỗi có kiểm tra "mở file source" của handler cũ.
Không làm yếu ranh giới hành động. Sáu menu chính hiện đã đúng thứ tự File, Edit, Insert,
View, Format, Help.

## 2. Kiểm kê đầy đủ menu editor-root

### File
`shell.rs:70–150`; 22 dòng trên nền tảng không phải Windows, 21 trên Windows

| Nhãn hiện tại (EN) | Điều kiện / phím | Handler hiện tại | Đường vào đề xuất |
|---|---|---|---|
| Restore unsaved changes… | số bản nháp phục hồi > 0 | `confirm(RecoverDrafts)` | Banner phục hồi rõ ràng + lệnh có tên. Giữ File đến khi có lối vào banner ở mọi màn hình liên quan. |
| History… | P | `open_history` | History trên thanh đầu / menu tên project; cùng màn hình lịch sử. |
| Open project… | A; C+O | `OpenProject → show_project_dialog` | Open ▸ Project; giữ đường vào Dashboard. |
| Open file… | A | `show_file_dialog` | Open ▸ File; cùng picker. |
| Import project from ZIP… | A | `import_zip_project` | Import ▸ Project ZIP; giữ import có giới hạn và lifecycle hiện có. |
| Import file… | P | `show_import_dialog` | Import ▸ File; giữ đầu panel Files và ngữ cảnh đích thư mục. |
| Export PDF… | PDF | `ExportPdf → export_pdf` | Export ▸ PDF; giữ toolbar và menu tên project, theo kiểm tra file hiện tại/xuất PDF cũ của F07. |
| Download source (.zip)… | P | `DownloadSource → download_source` | Export ▸ Source ZIP; giữ menu tên project. |
| Version control… | P | `open_git` | Lệnh Git có tên / palette. Mở nhóm không chạy tác vụ. |
| Check for submission… | P | `open_preflight` | Menu tên project; kiểm tra local, không phải Submit từ xa. |
| Compile with retex (experimental) | không phải Windows; checkbox | `build_retex (transient)` | Bề mặt Compiler, opt-in cũ. Không lưu lâu dài hay cấp quyền trust/confinement khi điều hướng. |
| Word count | D | `WordCount → open_word_count` | Trực tiếp trong File, không đổi thuật toán đếm. |
| New LaTeX project… | A | `show_new_project_dialog(Article)` | Dashboard / điểm vào có tên; giữ lựa chọn template riêng. |
| New Typst project… | A | `show_new_project_dialog(TypstNote)` | Dashboard / điểm vào có tên; giữ lựa chọn template riêng. |
| New from template… | A | `NewFromTemplate → template_open/focus` | File New project…; cùng bộ chọn template. |
| Open sample | A | `show_sample` | Dashboard / welcome / lệnh có tên, giữ đường vào cũ đến khi test. |
| Dashboard | A | `request_release(Dashboard)` | Lệnh Dashboard có tên / palette. Không gán screen trực tiếp. |
| Save | D dirty; C+S | `Save → save(false)` | Trực tiếp trong File; lưu chủ động có kiểm tra. |
| Save all | có tài liệu dirty; C+Shift+S | `SaveAll → save(true)` | Trực tiếp trong File; giữ xử lý lỗi/kết quả một phần. |
| Compare file with disk | D | `file.compare_disk → FileComparison` | Lệnh cho file active ở Files; không âm thầm đổi đích sang dòng khác vừa bấm. |
| Reload clean file from disk | D sạch, không có draft chờ | `reload_clean_file → file.reload_clean` | Lệnh cho file active ở Files; giữ kiểm tra dirty/draft và reset editor. |
| Quit | A | `request_release(Quit)` | Quit có tên + nút đóng native/tích hợp; giữ dòng File đến khi đường vào có kiểm tra hoạt động. |

### Edit
`shell.rs:152–207`; 15 dòng

| Nhãn hiện tại (EN) | Điều kiện / phím | Handler hiện tại | Đường vào đề xuất |
|---|---|---|---|
| Undo | D; C+Z | `undo_redo(false)` | Trực tiếp; đúng editor/undo và focus. |
| Redo | D; C+Shift+Z | `undo_redo(true)` | Trực tiếp; cùng handler editor. |
| Select all | D; C+A | `select_all` | Trực tiếp; giữ vùng chọn thực của editor. |
| Toggle comment | D | `apply_format(ToggleComment)` | Editor/ngữ cảnh hoặc Format, thêm lệnh có tên. |
| Find… | D; C+F | `Find → search.open(false)` | Trực tiếp, chỉ tìm. |
| Find and replace… | D; C+Shift+F | `FindReplace → search.open(true)` | Replace trong Find và lệnh có tên; chỉ mở UI, không thay ngay. |
| Replace in open files… | D | `ReplaceInProject dialog` | Lệnh có tên cạnh Project Search; giữ preview/xác nhận và điều kiện D. |
| Find in project… | P; C+Shift+G | `FindInProject → open_project_search` | Rail / palette có tên; thoát Focus và focus ô tìm. |
| Find in PDF… | PDF | `ShowPdf → pdf.open_search` | Toolbar PDF hoặc lệnh có tên; mở lại preview nếu ẩn, rồi tìm. |
| Check spelling… | D | `check_spelling` | Lệnh chính tả có tên, không chỉ cài từ điển. |
| Autosave | A; checkbox | `autosave` | Settings Editor (đã có) / lệnh có tên; không đổi thời điểm lưu hay chính sách. |
| Settings… | A | `Settings → open_settings(Editor)` | File Settings và rail. |
| Local reference library… | A | `open_local_references` | Lệnh toàn cục có tên và Settings ReferenceLibrary, kể cả chưa mở project và Typst. |
| AI multi-file edit… | P | `open_ai_agent` | AI/palette có tên hiện có; tách preview payload và Send. |
| AI settings… | A | `open_settings(Ai)` | Settings AI; không tự gửi provider. |

### Insert
`shell.rs:209–309`; 17 dòng LaTeX, 11 Typst

| Nhãn hiện tại (EN) | Điều kiện / phím | Handler hiện tại | Đường vào đề xuất |
|---|---|---|---|
| Citation… | L, D, số mục bibliography > 0 | `cite_open; clear query` | Trực tiếp, cùng bộ chọn trích dẫn. |
| Refresh bibliography | L | `refresh_bibliography` | References (cùng refresh local; tôn trọng bản nháp reference đang chờ). |
| Find references… | P | `open_discover` | Lệnh tìm tài liệu ở References; khác Find references ngữ nghĩa của editor. |
| Import DOI… | P | `doi_open/focus; clear preview/error` | Lệnh References có tên; giữ preview mạng chủ động. |
| Import from Zotero… | P | `zotero_open/focus; clear items/error` | Lệnh References có tên; quy trình localhost chủ động hiện có. |
| Import bibliography file… | P | `import_bib_file` | Lệnh References nhập local có tên. |
| Math | A; handler cần D | `apply_format(Math)` | Math ▸ Inline; giữ ngữ nghĩa cũ. |
| Link | A; handler cần D | `apply_format(Link)` | Trực tiếp. |
| Cross reference | A; handler cần D | `apply_format(CrossReference)` | Trực tiếp. |
| Figure | A; handler cần D | `insert_text_at_cursor(FIGURE)` | Figure ▸ Chèn nhanh hình, template source theo ngôn ngữ project. |
| Table | A; handler cần D | `insert_text_at_cursor(TABLE)` | Table ▸ Chèn nhanh bảng, template theo ngôn ngữ project. |
| Equation | A; handler cần D | `insert_text_at_cursor(EQUATION)` | Math ▸ Phương trình khối, template source hiện có. |
| Snippets… | A | `open_snippets` | Trực tiếp; dialog snippet hiện có. |
| Figure designer… | L; handler cần P | `open FigureDesigner(root)` | Figure ▸ Designer; giữ root được chốt hiện có. |
| Table designer… | L | `open TableDesigner` | Table ▸ Designer; giữ điều kiện ngôn ngữ hiện có. |
| Equation designer… | L | `open EquationDesigner(preview_enabled = build_trusted)` | Math ▸ Designer; giữ trust cho preview. |
| Symbol… | L | `symbol_open/focus` | Trực tiếp; không giả lập picker Symbol Typst. |

### View
`shell.rs:837–903`; dòng phụ thuộc project, PDF và nền tảng

| Nhãn hiện tại (EN) | Điều kiện / phím | Handler hiện tại | Đường vào đề xuất |
|---|---|---|---|
| Command palette… | A; C+K | `palette.open` | Trực tiếp; giữ phím theo nền tảng. |
| Symbol info | D | `open_semantic_info` | Lệnh ngữ nghĩa editor có tên. |
| Review comments | P | `open_review` | Rail Review/có tên; thoát Focus, mở panel, invalidate view. |
| Comments… | P | `open_comments` | Review Manage / có tên; giữ store theo mode và chặn draft chưa lưu. |
| Table cells… | D, L | `open_table_cells` | Lệnh editor có tên. |
| Headings… | D, L | `open_headings` | Lệnh editor có tên. |
| Vim keys | A; checkbox | `vim (transient)` | Bề mặt tùy chọn editor / có tên. Không thêm lưu lâu dài. |
| System / Light / Dark | A; 3 dòng radio | `components::theme_menu` | Appearance ba lựa chọn hiện có; giữ ngữ nghĩa tùy chọn chủ động. |
| Language | A; submenu EN/VI | `i18n::languages/set_language` | Appearance bộ chọn ngôn ngữ hiện có. |
| Layout group (all rows below) | A; dòng native có điều kiện | `layout_menu` | Nhóm Layout trong View hoặc submenu Layout ▸ thật; nút Layout trên thanh đầu vẫn giữ. |
| Zoom in | PDF; handler phím thực nhận C+Equals hoặc C+Plus | `ZoomIn → pdf.zoom_in` | PDF zoom ▸; toolbar/palette. |
| Zoom out | PDF; C+- | `ZoomOut → pdf.zoom_out` | PDF zoom ▸; toolbar/palette. |
| Present | PDF, số trang > 0 | `start_presenting` | Trực tiếp; chỉ Presenter toàn màn hình hiện có. |
| Fit width | PDF; C+0 | `FitWidth → pdf.fit_width` | PDF zoom ▸; toolbar/palette. |
| Go to definition | P, D; F12 | `go_to_definition` | Lệnh ngữ nghĩa có tên; giữ F12. |
| Find references | P, D | `find_references` | Lệnh tham chiếu ngữ nghĩa; khác tìm tài liệu. |
| Jump PDF to cursor | P, L, PDF UpToDate | `sync_forward` | Lệnh SyncTeX có tên; giữ kiểm tra thế hệ PDF đã xác nhận hiện tại trong F07. |

### Format
`editor.rs:1755–1805`; D cho toàn bộ menu trên; 15 LaTeX / 12 Typst

| Nhãn hiện tại (EN) | Điều kiện / phím | Handler hiện tại | Đường vào đề xuất |
|---|---|---|---|
| Bold | D; C+B | `apply_format(Bold)` | Trực tiếp; cùng thao tác Code/Visual. |
| Italics | D; C+I | `apply_format(Italic)` | Trực tiếp; cùng thao tác Code/Visual. |
| Bullet list | D | `apply_format(BulletList)` | Trực tiếp. |
| Numbered list | D | `apply_format(NumberedList)` | Trực tiếp. |
| Increase indentation | D | `apply_format(Indent)` | Trực tiếp. |
| Decrease indentation | D | `apply_format(Outdent)` | Trực tiếp. |
| Normal | D | `apply_format(Heading(0))` | Kiểu đoạn; trực tiếp ở rộng, Styles ▸ khi nhỏ. |
| Section | D | `apply_format(Heading(1))` | Cùng nhóm kiểu đoạn. |
| Subsection | D | `apply_format(Heading(2))` | Cùng nhóm kiểu đoạn. |
| Subsubsection | D | `apply_format(Heading(3))` | Cùng nhóm kiểu đoạn. |
| Paragraph | D | `apply_format(Heading(4))` | Cùng nhóm kiểu đoạn. |
| Subparagraph | D | `apply_format(Heading(5))` | Cùng nhóm kiểu đoạn. |
| Center | D, L | `apply_format(Center)` | Giữ nhóm căn lề. |
| Flush left | D, L | `apply_format(FlushLeft)` | Giữ nhóm căn lề. |
| Flush right | D, L | `apply_format(FlushRight)` | Giữ nhóm căn lề. |

### Help
`shell.rs:322–339`; 4 dòng

| Nhãn hiện tại (EN) | Điều kiện / phím | Handler hiện tại | Đường vào đề xuất |
|---|---|---|---|
| Install compilers… | A | `open_setup(None)` | Điểm setup có tên (Settings hoặc palette, không thêm menu thứ bảy). Mở không tự tải/cài. |
| MCP server… | A | `open_mcp_server` | Điểm setup có tên; không tự chạy process/đổi quyền. |
| Keyboard shortcuts | A | `shortcuts_open` | Trực tiếp; cập nhật nhãn/phím theo bảng. |
| About PHO Typeset | A | `about_open` | Trực tiếp; rail Help hiện có có thể tiếp tục mở About. |

**Điểm vào mới đề xuất chỉ dùng lại tác vụ hiện có:**

- File → New file…: dùng quy trình FileAction có kiểm tra như đầu panel Files
  (`shell.rs:568–574,692–703`) hoặc `TreeAction::NewFileIn` (`tree.rs:90–94,146–154`).
  Chỉ bật khi có project; mặc định root project rõ ràng hoặc đích thư mục hiện tại được chọn rõ;
  không thêm API tạo file hay tự Save/Build.
- View → Code / Visual: alias nút chọn hai giá trị hiện có (`editor.rs:1119–1123`),
  không phải quyền review hay mode soạn thứ ba. Giữ source chuẩn, WYSIWYG theo ngữ nghĩa
  được hỗ trợ, không bảo đảm ngắt trang PDF; giữ trạng thái workspace/mặc định hiện tại,
  không thêm setting lưu trữ.
- Insert → Comment…: alias `open_comments` nhận biết mode và quy trình neo có kiểm tra hiện có
  khi phù hợp. Tạo comment mới vẫn cần neo vùng source thực sự được chọn, kiểm tra mode/store và
  Add/Save chủ động. Không suy ra được neo rỗng/không chọn, không bỏ bảo vệ detached/pending/dirty.
- Help chỉ dẫn tài liệu local đã đóng gói nếu thật sự có đích. Các lệnh setup ở Settings
  hoặc palette có tên, không phải menu chính thứ bảy.

**Bẫy đường vào:** rail Bibliography ẩn ở Typst (`shell.rs:495–500`), nhưng discovery,
DOI, Zotero và nhập file bibliography hiện chỉ có điều kiện P; thư viện local là A.
Không chuyển tất cả các lệnh này vào rail chỉ LaTeX. Cần lệnh có tên toàn cục giữ đúng
predicate, kể cả chưa có project với chức năng hỗ trợ; nếu chưa có thì giữ dòng Insert/Edit.
Phân biệt “Find references…” (tìm tài liệu) và “Find references” (tham chiếu ngữ nghĩa).

## 3. Layout và menu tên project

### Layout trên thanh đầu — cũng được hiện trong View
`shell.rs:905–936`; `window_chrome.rs:74–81`

| Nhãn hiện tại (EN) | Điều kiện / phím | Handler hiện tại | Đường vào đề xuất |
|---|---|---|---|
| Split view | A; radio | `pane_layout = Split; focus_mode = false` | Giữ Layout trên thanh đầu; View dùng chung. |
| Editor only | A; radio | `pane_layout = EditorOnly; focus_mode = false` | Cùng bố cục. |
| PDF only | A; radio | `pane_layout = PdfOnly; focus_mode = false` | Cùng bố cục. |
| Focus mode / Exit focus mode | A; C+Shift+M | `toggle focus_mode` | Giữ bật/tắt Focus không phá dữ liệu. |
| Reset layout | A | `reset layout/left/panel ratios; clear Focus` | Giữ trong Layout; không reset tùy chọn không liên quan hay tài liệu. |
| Project and outline | A; checkbox | `show_left; clears Focus on toggle` | Giữ trong Layout. |
| Show breadcrumbs | A; checkbox | `show_breadcrumbs` | Giữ trong Layout (View có thể dẫn đến). |
| Show equation preview | A; checkbox | `equation_preview` | Giữ trong Layout; tôn trọng trust, Settings đã có cùng tùy chọn. |
| Use system title bar | chỉ desktop đủ điều kiện; checkbox | `window_chrome::menu_preference` | Giữ fallback native trong Layout đúng điều kiện. |

### Menu tên project (caption root chỉ đọc)
`shell.rs:410–463`

| Nhãn hiện tại (EN) | Điều kiện / phím | Handler hiện tại | Đường vào đề xuất |
|---|---|---|---|
| Export PDF… | P, PDF | `ExportPdf → export_pdf` | Giữ điểm trùng File/toolbar. |
| Download source (.zip)… | P | `DownloadSource → download_source` | Giữ cùng đường vào File. |
| Check for submission… | P | `open_preflight` | Giữ kiểm tra local. |
| Main document… | P | `open_main_selector` | Giữ quy trình reset main / release. |
| Project history… | P | `open_history` | Giữ cùng History trên thanh đầu. |
| Rename project… | P, có store | `open_rename_project(title)` | Giữ đổi tên chỉ metadata. |

Nút History trên thanh đầu (`shell.rs:452–458`) là A: khi bấm luôn gọi `open_history`,
handler báo lỗi nếu chưa có project; khác File/Palette History (P). Giữ phân biệt này
trong test đường vào và dùng cùng handler. Nút Layout trên thanh đầu dùng cùng `layout_menu`. Minimize, Maximize/Restore, Close
native/tích hợp, vùng kéo/resize và fallback giữ chrome hiện có; Close gọi
`request_release(Quit)`. Không đặt thao tác editor vào vùng kéo/resize cửa sổ.
Nút compact chỉ icon vẫn cần tên truy cập được.

## 4. Danh mục palette dùng chung thực tế và phím tắt

`palette.rs:13–93`, `shell.rs:1004–1112`. Giữ cả 22 ID ổn định, nhãn,
predicate bật và dispatch dùng chung giữa menu, toolbar, shortcut và danh mục JSON có kiểm tra.
Thêm alias tìm kiếm UI không được vô tình tạo đường gọi chương trình JSON/MCP mới cho
hành động nhạy cảm.

| ID ổn định | Nhãn hiện tại (EN) | Phím | Điều kiện | Handler | Đường vào ngoài palette |
|---|---|---|---|---|---|
| `build.run` | Compile | C+Enter | P và không đang build | `build(ctx)` | Nút Compile tách |
| `build.cancel` | Stop compiling | — | đang build | `cancel_build` | Nút Compile tách |
| `file.save` | Save | C+S | D dirty | `save(false)` | File |
| `file.save_all` | Save all | C+Shift+S | có tài liệu dirty | `save(true)` | File |
| `editor.find` | Find… | C+F | D | `search.open(false)` | Edit / toolbar tìm |
| `editor.replace` | Find and replace… | C+Shift+F | D | `search.open(true)` | Thanh Find / lệnh có tên |
| `project.search` | Find in project… | C+Shift+G | P | `open_project_search` | Rail Search |
| `ui.show_pdf` | Show PDF | C+Shift+P | P | `show pane; Preview tab; clear Focus` | PDF / lệnh có tên |
| `ui.show_log` | Show compile log | C+Shift+L | P | `show pane; Log tab; clear Focus` | Log biên dịch / lệnh có tên |
| `project.open` | Open project… | C+O | A | `show_project_dialog` | File Open / Dashboard |
| `ui.new_from_template` | New from template… | — | A | `template_open + focus` | File New project / Dashboard |
| `ui.ai_agent` | AI multi-file edit… | — | P | `open_ai_agent` | Lệnh AI có tên |
| `ui.settings` | Settings… | — | A | `open_settings(Editor)` | File / rail |
| `ui.history` | History… | — | P | `open_history` | History / menu tên project |
| `document.stats` | Word count | — | D | `open_word_count` | File |
| `spell.check` | Check spelling… | — | D | `check_spelling` | Lệnh chính tả có tên |
| `project.export_zip` | Download source (.zip)… | — | P | `download_source` | File Export / menu tên project |
| `ui.export_pdf` | Export PDF… | — | PDF | `export_pdf` | File Export / menu tên project / toolbar |
| `ui.zoom_in` | Zoom in | C+= (also +) | PDF | `pdf.zoom_in` | View PDF zoom / toolbar |
| `ui.zoom_out` | Zoom out | C+- | PDF | `pdf.zoom_out` | View PDF zoom / toolbar |
| `ui.fit_width` | Fit width | C+0 | PDF | `pdf.fit_width` | View PDF zoom / toolbar |
| `ui.dashboard` | Dashboard | — | A | `request_release(Dashboard)` | Lệnh Dashboard có tên |

Điểm vào palette hiện có là C+K. `palette.rs:133–257` hiển thị tối đa 12 dòng trước khi
cuộn, giới hạn 200 kết quả, tìm theo nhãn bản địa hóa và ID ổn định, chỉ tìm file text khi
query không rỗng. Palette lọc bỏ lệnh disabled nên không thể là bằng chứng duy nhất cho
khả năng tìm mọi lệnh đang vô hiệu/có điều kiện. Chọn file dùng `open_file_at`; khi đóng,
trả focus trước đó (`shell.rs:977–1002`). Bổ sung alias có tên và giải thích trạng thái
disabled cần thiết trước khi bỏ dòng cũ; giữ ID lệnh hiện có, không viết cách chạy thay thế.

Phím khác hiện có (không phải ID palette mới): C+Shift+M bật/tắt Focus; C+B/I định dạng,
C+Z/C+Shift+Z/C+A soạn thảo; F12 tới định nghĩa; C+W đóng tab qua release có kiểm tra;
C+Tab/C+Shift+Tab và C+1…9 đổi tab; C+K mở palette.
Tab/Up/Down/Enter chọn gợi ý editor đúng ngữ cảnh; Esc đóng dialog/gợi ý đang sở hữu input;
tìm/chọn PDF có ngữ cảnh riêng. Bảng phím tắt (`dialogs.rs:3830–3852`) hiện có 21 dòng,
thiếu C+K và một số phím menu trực tiếp. Cập nhật bảng theo dispatch thật trong M1/M2,
không tự thêm phím tắt Overleaf chưa hỗ trợ.

## 5. Điểm vào ngữ cảnh và trùng lặp phải giữ

Đây là các lối vào thay thế và tác vụ thuộc ngữ cảnh hiện có. M1 không thiết kế lại
cơ chế lưu, nội dung modal, parser/engine hay ranh giới trust của chúng.
Đường vào có tên phải gọi cùng handler và phạm vi được chọn, không mô phỏng bấm nhầm file,
dùng đường dẫn chưa kiểm tra hay buộc vào trạng thái project cũ.

| Bề mặt / mốc | Nút và tác vụ hiện có | Giữ hành vi / nơi đề xuất |
|---|---|---|
| Rail (`shell.rs:465–519`) | File tree, Project search, Bibliography (L), Review comments; Help→About; Settings→Editor | Giữ bật/ẩn panel, focus tìm kiếm và invalidate Review. Cần alias References toàn cục như trên. |
| Đầu panel Files, tree, outline (`shell.rs:521–705`, `tree.rs:75–155`) | Hide panel; Import file, New file (P); dòng file Rename…, Copy path, Delete… (!main), New file…/Import file… vào thư mục cha rõ ràng; menu thư mục New file…/Import file…; mở/active file, disclosure và nhảy outline | Giữ danh tính đích, dialog mutation có kiểm tra và cấm xóa main; phân biệt tạo file root với thư mục. Compare/Reload tác động file active qua kiểm tra sạch/draft, không phải dòng bất kỳ vừa bấm. |
| Tab và toolbar editor (`editor.rs:976–1149`) | Kích hoạt/đóng tab có kiểm tra; Undo, Redo, Heading/Bold/Italic; More chứa heading và B/I ở compact, Math, Symbol (L), Link, Cross reference, Citation (!Typst), Figure, Table, Bullet/Numbered list; Find in file, Editor settings, Code/Visual, breadcrumbs | Giữ 2 mode, điều kiện hành động/vùng chọn thật, overflow và không đổi dữ liệu khi điều hướng; chiều rộng có thể ẩn nút trực tiếp nhưng không mất lệnh. |
| Tác vụ vùng chọn (`editor.rs:1209–1229`) | Fix grammar, Make concise, Suggest edit… | Giữ preview đúng phạm vi, Send chủ động, apply/Undo có kiểm tra. Mở menu không gửi AI. |
| Panel Review và Manage (`shell.rs:591–619`, `editor.rs:409–442`, `review_runtime.rs`) | Manage/Comments, Jump, Accept, Reject, Undo, Reconcile, hành động typed versioned và import/export | Giữ quy tắc decision/neo/receipt/draft chưa lưu và preview quản lý chủ động. Không thu các tác vụ theo dòng vào lệnh chung bỏ kiểm tra. |
| Bibliography (`bibliography.rs:106–204`) | Search, sort, Refresh bibliography, Local reference library, Find references…, Import .bib; Cite/Edit/Copy key/Rename/Open mỗi mục; bản nháp reference Save/Undo chủ động | Giữ lệnh P-only ngoài rail LaTeX và mặc định local/không mạng. Không tự refresh projection reference đang chờ có kiểm tra, tự đọc thư viện đã nhớ hay fetch khi mở panel. |
| Nút build và PDF (`pdf_pane.rs:148–222`, `lib.rs:2280–2327`) | Compile/Recompile hoặc Stop compiling; dropdown Auto compile, Draft mode (latexmk), Stop on first error, Project default và engine LaTeX, Settings; nút log/đếm và Back to PDF; Export PDF | Dùng chung build/stop, giữ trust/dirty/pending reference/retex confinement, không tự compile khi đi qua đường vào. Không đổi hành vi profile/engine. |
| Toolbar/overflow PDF (`pdf.rs:718–950`) | Find in PDF, zoom tùy chỉnh 25–400%, zoom ±, Fit width/height/page, preset 50/75/100/125/150/200/400%, annotate và Copy text đã chọn, page thumbnails (>1), đảo màu, Previous/Next (>1), ô số trang khi có trang | Tất cả tới được khi cửa sổ thấp/hẹp, cuộn popup không cuộn tài liệu. Đối chiếu gate thế hệ PDF được chấp nhận/hiện tại thực tế của F07 cho export, SyncTeX, preflight và annotation đang làm. Giữ Presenter toàn màn hình. |
| Settings (`dialogs.rs:3536–3733`, `app_dialogs.rs:604–670`) | Editor: Autosave, Line wrapping, Equation preview, font 10–22; Spelling: ngôn ngữ/từ điển local; Compiler: project default/engine, Auto compile, Draft, Halt; Appearance: theme/ngôn ngữ; AI: provider/model/key hiện có; ReferenceLibrary: Open chủ động | Settings hiện chỉnh bản nháp rồi Save chủ động, không cùng thời điểm với toggle trực tiếp View/Edit. Giữ Vim/retex tạm thời không persist; không thêm field hay đổi provider/trust/quyền để chuyển vị trí. |
| Welcome, Dashboard, History (`shell.rs:812–834`, `dashboard.rs`, `history_view.rs`) | New project/LaTeX/Typst/template, Open project, Open file (welcome), sample, Resume, recovery/history, setup/help/shortcut, Quit có kiểm tra; hành động dòng registry | Sáu menu editor có thể vắng ở các màn hình này. Giữ các đường vào trực tiếp phù hợp và phục hồi nổi bật; giữ kiểm tra metadata registry chính xác của F05. |

### Bảng riêng Dashboard: màn hình ba menu và tác vụ registry

`dashboard.rs:198–264` vẽ **File, Edit, Help**, không phải sáu menu editor; giữ đường vào
riêng của màn hình này. Lệnh trên thanh đầu bật kể cả chưa có project hay thư viện lưu được
(theo lifecycle/xác nhận bao quanh, `lib.rs:1905–1940`). Dispatch `DashboardAction`
hiện có là chủ sở hữu, không làm cách chạy lệnh editor thứ hai.

| Bề mặt / nhãn Dashboard (EN) | Điều kiện và handler hiện tại | Giữ / nơi đề xuất |
|---|---|---|
| File → New project | Luôn bật; `NewProject → show_new_project_dialog(Article)` | Giữ New project trực tiếp ở File và nút chính đầu trang. |
| File → New from template… | Luôn bật; `NewFromTemplate` mở/focus bộ chọn | Giữ bộ chọn; card Templates dùng `NewFromTemplateKind(kind)`. |
| File → Open folder… | Luôn bật; `ImportProject → show_project_dialog` | Giữ picker trực tiếp ở File/sidebar (mở project, không phải import cloud mới). |
| File → Open sample | Luôn bật; `OpenSample → show_sample` | Giữ File/sidebar trực tiếp. |
| Edit → System / Light / Dark | Ba lựa chọn radio; `components::theme_menu` | Giữ đường vào theme chủ động ở Dashboard kể cả khi chuyển menu editor. |
| Edit → Use system title bar | Chỉ desktop đủ điều kiện; `window_chrome::menu_preference` | Giữ fallback native hiện có. |
| Edit → Language (English / Tiếng Việt) | Submenu radio; `i18n::languages/set_language` | Giữ EN/VI truy cập được ở Dashboard, không chỉ editor. |
| Help → Install compilers… | Luôn bật; `InstallCompilers → open_setup(None)` | Mở setup hiện có; không tự cài. |
| Help → Keyboard shortcuts | Luôn bật; `Shortcuts → shortcuts_open` | Giữ trợ giúp trực tiếp. |
| Help → About PHO Typeset | Luôn bật; `About → about_open` | Giữ About trực tiếp. |
| Caption tích hợp | Chỉ khi chrome active; Minimize, Maximize/Restore (không fullscreen), Close → `Quit` | Giữ vùng kéo và fallback native; Close gọi `request_release(Quit)`, không thoát trực tiếp. |

**Menu ⋯ dòng Dashboard** (`dashboard.rs:759–817,860–892,932–1040,1074–1128`).
Dòng là record registry đang hiện, không phải tài liệu editor active. Truyền đúng ID/root
thực và các predicate hiện có, không đổi metadata chỉ vì mở menu.

| Nhãn chính xác (EN) | Điều kiện dòng / dispatch tại mốc | Giữ hành vi |
|---|---|---|
| Open | !missing && !trashed; `RowAction::Open(root)` | Cùng đường click dòng/title mở được hoặc Enter tìm kiếm với đúng một kết quả mở được; `request_release(Open)` với kiểm tra main/dirty/resume cũ. |
| Rename… | Mọi dòng; `Rename(id,title) → Edit(Rename)` | Save title chủ động; chỉ metadata, không đổi tên thư mục/source. |
| Add tag… | Mọi dòng; `AddTag(id) → Edit(AddTag)` | Dialog/save tag chủ động đúng ID. |
| Remove tag {tag} | Một lệnh cho mỗi tag thực; `RemoveTag(id,tag) → remove_tag_and_save` | Giữ ID record, nội dung tag đã chọn, kiểm tra không phân biệt hoa/thường và rollback nếu lưu lỗi; >5 tag dùng cuộn. |
| Add to favorites / Remove from favorites | Nhãn theo cờ favorite; `Favorite(id,!favorite)` | Chỉ toggle metadata hiện có. |
| Archive / Unarchive | Nhãn theo cờ archive; `Archive(id,true/false)` | Chỉ toggle metadata hiện có. |
| Trash / Restore | Nhãn theo cờ trash; `Trash(id,true/false)` | Cờ metadata hiện có; tại mốc chặn active root khi đặt Trash, đã mở rộng mọi root đang mở ở #55; không xóa file/recovery. |
| Locate… | Chỉ record missing; `Locate(id) → locate` | Picker thư mục chủ động, relocate có kiểm tra; nút Locate trực tiếp trùng menu dòng. |
| Remove from list… | Mọi dòng; `Remove(id,title) → confirm_remove` | Tại mốc thanh xác nhận một record có Remove from list / Cancel và Esc; chỉ xóa record registry sau xác nhận, không xóa project trên đĩa. F05 #50 đã merge với xác nhận/publication/bảo vệ open root chặt hơn; đối chiếu tại main hiện tại. |

Toolbar chọn nhiều tại mốc (`dashboard.rs:438–472,538–550,895–924,1086–1128`):
Select all projects chỉ bật/tắt ID đang hiện; giữ check từng dòng và Clear selection;
lọc section/tag/search loại lựa chọn ẩn. Trash chỉ có Restore selected khi có record
được chọn đã trashed; Archive có Unarchive selected khi có record được chọn archived;
các section khác có Archive selected (!archived && !trashed), Unarchive selected (archived),
Trash selected (!trashed) khi có record chọn đang hiện mà hành động áp dụng được.
Lựa chọn hỗn hợp chỉ đổi tập con áp dụng, giữ chặn active root khi Trash tại mốc, lưu registry
và báo trạng thái hiện có; không biến hành động cờ thành Remove. Bulk **Remove selected from
list…** F05 không thuộc mốc kiểm kê này và đã merge ở #50; giữ đúng xác nhận
all-or-none tập chọn đang hiện của F05 khi đối chiếu đường vào. Guard Trash active root tại mốc
đã thay bằng guard mọi root đang mở ở #55.
Không thêm bulk action hay hành vi metadata trong M1 điều hướng.

Giữ section sidebar Dashboard (All, Recent, Favorites, Templates, Workspace, Archive, Trash),
lọc/đếm tag, Clear tag filter, tìm project/template và sắp xếp, Back to editor khi resume
được, card template, tên truy cập tag/path của dòng và overflow compact.
Focus ô tìm bằng Slash/C+F khi không có widget focus hay xác nhận edit/remove
(`dashboard.rs:388–394`); Enter chỉ mở đúng một kết quả project áp dụng được.
Không thêm "shared projects", upload hay tài khoản từ xa.

## 6. Chưa hỗ trợ hoặc tách phạm vi riêng

Không đưa control trống/giả. New folder (tạo thư mục có kiểm tra, quyết định R2 riêng còn hoãn);
Make a copy (FP3a R2); regex Find (FP2 R2, thay thế đã hỗ trợ regex); xóa cache sinh ra rồi
build lại (FP3b R2); Visual sửa cấu trúc bảng/hình/phương trình (FP4); viewer PDF phụ không
toàn màn hình hoặc export DOCX/HTML/Markdown (FP7 R3); Upload/Submit cloud, tài khoản, sửa chung,
history/chat/sync/Premium; nút AI Abstract/Keywords/Title hay provider mới; toggle hiển thị tab
editor (chưa có). Giữ đúng chức năng local thực tế và hai mode Code + Visual.
Không suy ra phê duyệt R2/R3 từ bản kiểm kê.

## 7. Sổ triển khai và test M1/M2 (tương lai, chưa chạy)

**M1a — bảo toàn đường vào trước.** Trong PR điều hướng riêng, thêm lệnh có tên còn thiếu
và test chuột, bàn phím, AccessKit trước khi bỏ dòng: phục hồi kể cả chưa mở tài liệu;
Git/setup; compare/reload file active và New file rõ đích; thư viện local/discovery/import
đúng mode kể cả ngoài rail LaTeX; sample, Dashboard/Quit, mở Comment;
ngữ nghĩa/định nghĩa/tham chiếu/SyncTeX; tùy chọn thực có và hai mode.
Dùng cùng handler và predicate. Giữ đường cũ khi chưa test thay thế.
R1 không đổi schema lưu trữ hoặc ngữ nghĩa ghi. Đổi setting lưu trữ/đường ghi source/ranh giới
trust cần phạm vi R2 riêng theo [Secure SDLC](SECURE-SDLC.vi.md); đổi quyền build hay xác nhận, dependency,
CI/release, chính sách bảo mật là R3 chỉ người có thẩm quyền, PR riêng.

**M1b — gom menu gọn.** Sau khi test đường vào đạt, xếp sáu menu theo
[FP1/M0–M2](OVERLEAF-FEATURE-ROADMAP.vi.md), lệnh thường chọn trực tiếp,
submenu một cấp, mode/style thực hỗ trợ, alias có tên truy cập được và Layout/History.
Giữ dòng cũ nếu chưa có đích tương đương được test; cập nhật hướng dẫn đường vào và catalog
EN/VI. Dùng VUX-4 cho trình bày, không làm PR style thứ hai.
Chỉ merge PR sau review độc lập, gate đầy đủ và CI đúng head đã review; bản M0 không khẳng định
đã merge runtime hay nghiệm thu.

**M2 — mục tiêu kiểm thử:**

- Liệt kê tất cả dòng trên và 22 ID: bề mặt cũ→mới, handler, predicate chính xác,
  phím/check/radio, file/project/fixture được chọn đúng và tác động tương đương; chưa có
  project/document/PDF, Typst/LaTeX, source sạch/dirty, phục hồi đang chờ, reference đang chờ,
  PDF chưa xác minh/cũ/hiện tại, field Review dirty, Focus, editor-only, PDF-only,
  Dashboard/History/welcome, chrome native đủ/không đủ điều kiện. Kiểm đường cũ được giữ
  đến khi tương đương. Chỉ fixture tổng hợp, không dùng dữ liệu người dùng.
- Điều hướng menu: click thật và focus bàn phím, role/tên/enabled/check/selected AccessKit
  và tọa độ có nghĩa, Left/Right mở/lùi, Up/Down di chuyển, Enter/Space chỉ chạy một lần,
  Esc submenu→gốc→trả focus nút mở. Khi popup/modal/palette sở hữu input không để
  Space/Enter/shortcut/IME chạy vào editor bên dưới hay gọi hai lần; đóng popup không nuốt
  gõ source bình thường. `shell.rs:1194–1266` xử lý shortcut toàn cục trước khi vẽ menu;
  `components.rs:172–213` vẽ nhãn/phím nên có nguy cơ chồng chữ khi hẹp.
  `components::menu_for` (`components.rs:259–265`) hỗ trợ kích hoạt bàn phím/AT.
  Dùng đúng stack submenu: compact More Heading từng tự đóng menu cha khi mở popup riêng.
  Giữ test `shortcuts_share_the_palette_command_catalog`,
  `ctrl_k_opens_the_palette_without_editing_the_focused_editor`,
  `compact_toolbar_heading_is_accessible_and_formats_source`.
- Release/dữ liệu/trust: `lifecycle.rs:8–64` là điểm vào release; đổi project, reset main,
  Quit, feedback chưa lưu và xác nhận file dirty, draft phục hồi, thao tác metadata/review
  giữ kiểm tra (cùng ID/sample ổn định, xác nhận một lần). Build giữ kiểm tra buffer dirty,
  phục hồi reference, trust và retex confinement (`lib.rs:2085+`); preview+Send AI/mạng
  và picker chủ động giữ nguyên. Mở/hủy menu hoặc chọn nhóm điều hướng không ghi source,
  chạy build, gửi AI/mạng, mutate registry, cài compiler, chạy MCP hay commit draft. Tác vụ cụ thể
  chủ động giữ bảo vệ; kiểm byte source/draft, revision, vùng chọn, đích khi hủy/lệnh stale.
- Hình ảnh compact: EN/VI sáng/tối, logic 900×600, 1024×768, 1366×768, 1920×1080;
  100/125/150% ca nhỏ; giới hạn popup trong viewport, cuộn popup không cuộn tài liệu,
  đổi hướng submenu sát mép, nhãn/phím không chồng. Gồm Layout, PDF zoom, title/vùng kéo,
  trạng thái disabled/rỗng/active; người dùng review và bằng chứng headless, vẫn cần
  QA bàn phím native, IME, AccessKit/AT/window-manager Linux/Windows/macOS.
- Cập nhật câu dẫn cũ trong code + i18n EN/VI và hướng dẫn sản phẩm:
  `editor.rs:97,1193` (File → Compare file with disk / Restore Unsaved Changes);
  `bibliography.rs:197` (hint DOI-from-File vốn đã không đúng);
  `dialogs.rs:3516` (Help → MCP server); comment đường vào Vim và bảng phím.
  Giữ hành vi có kiểm tra và đường phục hồi rõ, không giữ chữ chỉ vị trí menu đã cũ.
  Chỉ cập nhật bảng thiết kế đã thực hiện sau kiểm chứng và merge.

Mỗi PR ghi base/head, đường vào và diff đã bao quát, kết quả test, reviewer độc lập,
gate đầy đủ `REQUIRE_SNAPSHOTS=1 ./scripts/security-check.sh`/CI, nghiệm thu native còn mở
và giới hạn giữ nguyên. Bảng này là kiểm kê, không khẳng định M1/M2 hay đường thay thế đề xuất
nào đã đạt.
