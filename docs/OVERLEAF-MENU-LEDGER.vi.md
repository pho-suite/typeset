# PHO Typeset: bảng ánh xạ đường vào menu M0

[English](OVERLEAF-MENU-LEDGER.en.md) · [Roadmap menu và tính năng](OVERLEAF-FEATURE-ROADMAP.vi.md) · [Roadmap giao diện](OVERLEAF-UX-ROADMAP.vi.md)

**Quyết định thiết kế, 24/12/2026 — chỉ kiểm kê/lên kế hoạch R0.** Đã đối chiếu mã nguồn tại
main `7402403a5b41c4ca3eef1863450077ab0593c5b6` (PR48) và ứng viên roadmap PR49
`e8fe44068d0ab20c87961ac39a29cb4d6a015fb2` (mã UI giống hệt).
Tài liệu không đổi hay xóa đường vào thực thi nào; cột cuối là vị trí đề xuất, không phải
tính năng đã giao hay đường thay thế đã kiểm chứng. Đối chiếu lại đúng ứng viên triển khai/rebase,
nhất là F03/F05/F07, trước khi bỏ đường vào cũ.
Không cấp quyền build, thay đổi quyền, gọi mạng, schema lưu trữ hay quyết định bảo mật mới.

**Trạng thái hiện tại:** [Chỉ mục roadmap](ROADMAP-STATUS.vi.md). M0 #54 đã merge chỉ kiểm kê. Mục 1–7 giữ bản rà lịch sử và vị trí đề xuất. Mục 8 mới đối chiếu runtime đã merge đến #60 tại main chính xác `9eec75cc07e8f4903336b1c004720ad4d99fb47e`; dùng predicate và ranh giới handler hiện tại ở đó, rồi kiểm lại ứng viên M1 thực trước khi thêm alias hay bỏ đường cũ.

**Đường vào hiện tại trên main (25/12/2026, PR80 `e30e678`):** M1a #65/#67, mở/focus palette #74, [M1b-1 File/Edit #75](M1B-FILE-EDIT.vi.md), [M1b-2 các root khác #76](M1B-OTHER-MENUS.vi.md) theo phạm vi đã merge. Dùng đường một cấp ở trang bằng chứng thay đường phẳng lịch sử dưới đây (ví dụ File → File on disk/Project tools, Edit → Search/Preferences, View → Layout/PDF zoom & navigation, Format → Styles). Giữ guard/handler mọi lệnh lá và 22 ID; Dashboard menu riêng và Layout chung đầu trang còn. Mục 7–10 là kế hoạch/candidate lịch sử, không phải trạng thái merge hiện tại. M2/native QA đường vào toàn diện còn mở. Giữ nguyên bằng chứng lịch sử.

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
toàn màn hình (FP7 R3); Upload/Submit cloud, tài khoản, sửa chung,
history/chat/sync/Premium; nút AI Abstract/Keywords/Title hay provider mới; toggle hiển thị tab
editor (chưa có). Giữ đúng chức năng local thực tế và hai mode Code + Visual.
Không suy ra phê duyệt R2/R3 từ bản kiểm kê.
Đề xuất FP7b xuất Markdown, HTML và DOCX đã được loại khỏi roadmap Typeset đang triển
khai ngày 26/12/2026, không phải hoãn. Giữ các đường xuất PDF/ZIP source và Presenter
hiện có. Xem [roadmap tính năng](OVERLEAF-FEATURE-ROADMAP.vi.md).

## 7. Sổ triển khai và test M1/M2 (kế hoạch lịch sử; kết quả hiện tại liên kết ở trên)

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

## 8. Đối chiếu main hiện tại (24/12/2026, R0)

**Rà tĩnh mã nguồn, không triển khai hay nghiệm thu:** main
`9eec75cc07e8f4903336b1c004720ad4d99fb47e` (#60). So runtime đúng SHA với mốc mục 1–7
`7402403`/#48 và kiểm kê #54. F05 #50, chrome History #51, F07 #52, F03 #53 (chỉ đo),
F04 #55, bảng #56, completion Unicode #57, A2 #58 và F01 #59 đã nằm trong main này.
Mọi tham chiếu mục 8 dùng SHA hiện tại; tên file không có đường dẫn nằm trong
`crates/ui-egui/src/`. Lần rà này không build, chạy lại test, QA native, gọi mạng hay đổi runtime.
Test đã merge là ca regression cần giữ, không phải kết quả test alias mới. Rà lại nếu base triển khai đổi.

### 8.1. Điểm vào và danh mục hiện tại

- Sáu menu editor và tên/số dòng mục 2 không đổi: File 22 (21 trên Windows), Edit 15,
  Insert 17 LaTeX / 11 Typst, Format 15 / 12, Help 4, View có điều kiện với Layout inline
  (`shell.rs:70–339,837–936`; `editor.rs:1763+`). Chỉ predicate danh mục dùng chung Export PDF đổi (xem dưới).
  Phục hồi ở File vẫn `pending_recovery_count() > 0` → `confirm(RecoverDrafts)`, không phụ thuộc D;
  hint draft chờ trong editor (`editor.rs:1190–1193`) chỉ là chữ dẫn về File, chưa phải nút phục hồi
  mới có thể tới từ mọi màn hình. File Compare là D và Reload là D sạch, không draft chờ
  (`shell.rs:126–144`). New file trực tiếp vẫn ở header Files (P) hoặc thư mục cụ thể của cây
  (`shell.rs:568–574,692–704`; `tree.rs:74–155`), chưa là dòng File. Giữ Rename/Copy path/Delete
  (!main), Import theo thư mục, định danh file đã chọn và thao tác có kiểm tra; Compare/Reload chỉ file active.
- Menu tên project vẫn chỉ vẽ khi có project; sáu dòng `shell.rs:410–433` giữ nhãn root chỉ đọc,
  Export PDF (predicate mới), Source ZIP, preflight local, Main document, Project history và Rename
  chỉ metadata (có store). History đầu thanh (`shell.rs:452–459`) vẫn A → `open_history`; History File/palette vẫn P.
  Top Layout và View dùng cùng `layout_menu`. Chrome tích hợp compact có thể hiện tên project thành icon
  thư mục hoặc ẩn khi thiếu chỗ; không biến nó thành lối vào duy nhất (`shell.rs:340–463`).
- Rail (`shell.rs:465–519`): Files toggle, Search/Review toggle gọi `open_project_search`/`open_review`
  (thoát Focus, hiện panel, focus search/invalidate Review; `lib.rs:2382–2394`) kể cả chưa có project;
  gate P của menu/danh mục tương ứng vẫn khác. Rail Bibliography chỉ LaTeX, nhưng Insert discovery/DOI/
  Zotero/import bibliography vẫn P và Edit Local reference library là A
  (`shell.rs:195–243,495–500`; `local_references.rs:196–216`; `bibliography.rs:30,106–204,350+`).
  Mở thư viện local reset sample/plan đã chọn; không tự đọc thư viện khi khởi động hay tự import.
  Settings, tác vụ entry Bibliography và Review Manage giữ handler và phạm vi theo ngữ cảnh hiện có.
- Tab/toolbar editor vẫn Close có bảo vệ, More compact (heading ngay trong cùng popup), tác vụ theo ngôn ngữ
  và đúng hai Code/Visual (`editor.rs:973–1149`). Fix grammar/Make concise/Suggest edit… chỉ vùng chọn
  (`editor.rs:1190–1229`), không ID lệnh mới. Comments…/Manage ở View là P và dùng `open_comments`
  với guard feedback chưa lưu/store đúng mode (`editor.rs:409–442`; `review_runtime.rs:335–379`);
  không tự Add, không biến Accept/Reject, Undo, đối soát thủ công, import/export hoặc upgrade thành lệnh chung.
  Giữ Save/Undo reference chờ, Save/checkpoint Review chủ động, guard import/export/anchor/receipt cũ và draft chưa lưu.
- Format giữ D (căn lề D/L), View Table cells giữ D/L và lệnh hiện có; #56 chỉ giới hạn chèn/xóa hàng engine vào thân/header
  đã xác minh (`crates/engine/src/tables.rs`). #57 sửa con trỏ scalar / prefix byte đã kiểm,
  đường dẫn và hậu tố Unicode mơ hồ trong `editor.complete`; #58 bảo vệ math literal sao và thứ tự trong
  `editor.rewrite.preview/check/apply` (`crates/engine/src/completion.rs`, `rewrite.rs`, `lib.rs`;
  `ai_flow.rs:80–139,237+`). Đó là guard tác vụ, không phải route mới, năng lực AI mới hay parser tổng quát.
  Giữ preview/Send/Apply chủ động, không đổi khi từ chối, sửa chưa lưu/Undo thường, không tự Save/Build.
- Welcome (`shell.rs:812–834`) vẫn New project / Open project / Open file / Open sample.
  Dashboard riêng File/Edit/Help (`dashboard.rs:229–295`); setup/help/theme/ngôn ngữ khi chưa có project,
  template và Open folder, Resume (session active không bị record hiện hành ngăn), Quit dispatch qua
  `DashboardAction` ở `lib.rs:1917–1955`. Đích Docs/Help chỉ đọc mục 2 vẫn là đề xuất.

`palette.rs:13–123` không đổi (enum, ALL, ID/chuyển JSON), và `shell.rs:1004–1112` vẫn một dispatch UI định kiểu
cùng helper JSON có gate. Đúng **22** ID; nhãn và phím mục 4 vẫn hiện hành. Bảng sau kiểm predicate hiện tại,
không phải danh mục mới. A/P/D/L/C như mục 1; **V** = cờ đường dẫn preview đã chấp nhận
`loaded_pdf.is_some()` (có thể cũ/không trang); **E** =
`can_export_preview(): không load chờ && loaded_pdf_file.is_some()`. Cả hai không là bằng chứng nguồn hiện hành.

| ID ổn định | Predicate danh mục hiện tại → cùng handler | Đường vào / lưu ý phím hiện có |
|---|---|---|
| `build.run` / `build.cancel` | P && !running / running → build / cancel_build | Nút Compile split (Compile/Recompile/Stop compiling); C+Enter build, không phím hủy mới |
| `file.save` / `file.save_all` | D dirty / bất kỳ tài liệu dirty → save(false/true) | File, C+S / C+Shift+S; giữ kiểm tra Save thực tế |
| `editor.find` / `editor.replace` | D → search.open(false/true) | Edit/thanh Find, C+F / C+Shift+F; mở UI, không replace ngay |
| `project.search` | P → open_project_search | Edit, C+Shift+G; rail cũng toggle panel |
| `ui.show_pdf` / `ui.show_log` | P → thoát Focus, nếu EditorOnly đổi Split, chọn Preview/Log | C+Shift+P/L; Edit Find in PDF gọi ShowPdf; toolbar log/Back to PDF đổi tab |
| `project.open` | A → show_project_dialog | File, C+O; picker welcome/Dashboard dispatch riêng |
| `ui.new_from_template` | A → template_open/focus | File; Dashboard cũng mở chooser hoặc card cụ thể |
| `ui.ai_agent` | P → open_ai_agent | Edit; preview/Send chính xác hiện có |
| `ui.settings` | A → open_settings(Editor) | Edit, rail và Editor settings |
| `ui.history` | P → open_history | File; menu tên/top History có gate riêng như trên |
| `document.stats` / `spell.check` | D → open_word_count / check_spelling | File / Edit |
| `project.export_zip` | P → download_source | File / tên project; cùng picker chủ động |
| `ui.export_pdf` | **E** → export_pdf | Dòng command File/tên project, palette/JSON có gate; toolbar PDF Preview dùng E |
| `ui.zoom_in` / `ui.zoom_out` / `ui.fit_width` | V → pdf.zoom_in / zoom_out / fit_width | View, C+= (cả Plus) / C+- / C+0; toolbar dùng số trang riêng |
| `ui.dashboard` | A → request_release(Dashboard) | File và palette, không gán screen thẳng |

Palette C+K vẫn lọc lệnh disabled, tìm nhãn local/ID và file text tùy query; không là danh mục đủ menu/lý do disabled
(`palette.rs:133–257`). Giữ trả focus và `open_file_at` (`shell.rs:977–1002`). Dispatch phím global
`shell.rs:1186–1265` chạy sau khi màn hình riêng đã return, loại presenter và ngữ cảnh lifecycle/host live;
Focus toggle thêm gate dialog/palette/popup. Save/Open và F12 gọi handler trực tiếp (Save có kiểm tra changed/
reference-save riêng, `lib.rs:2031–2095`); kiểm tra danh mục khác không phải hàng rào phím/modal tổng quát.
Đặc biệt không khẳng định mọi phím sau mọi menu đều được consume. M1 phải test sở hữu input và không sửa source trùng;
giữ consume C+W/K, phím format, C+Tab/tab theo số và Undo/Redo/Select all theo editor hiện có.

### 8.2. Ranh giới record/vùng chọn Dashboard hiện tại (F04/F05)

| Điểm vào, code hiện tại | Predicate và tác động thực phải giữ |
|---|---|
| Dòng/menu (`dashboard.rs:813–878,918–956`) | Open !missing && !trashed; bấm dòng/tên hay Enter một kết quả hợp lệ mở đúng root qua Release::Open. Rename/Add tag/Remove tag/Favorite/Archive/Unarchive/Trash/Restore/Remove from list… vẫn là tác vụ hiện với ID record thật (Remove chụp cả record); Locate… chỉ khi missing. Trash/Remove không bị disable chỉ vì đang mở; guard lúc tác vụ từ chối. Remove tag giữ rollback chính xác hiện có (`1390–1409`). Không xóa file. |
| Vùng chọn/nhóm (`431–459,476–529,593–610,1345–1385,1461–1483`) | Search/tag/section chỉ giữ ID record thấy được; Templates xóa chọn. Select all toggle record thấy được, còn Clear selection. Trash section có Restore selected cho trashed; Archive có Unarchive selected cho archived; nơi khác Archive (!archived&&!trashed), Unarchive (archived), Trash (!trashed) khi có dòng đã chọn phù hợp. Flag tác động tập con phù hợp thấy được, không đổi nhãn thành Remove. Đường flag cũ gọi mutate/save và xóa chọn sau lần thử bulk kể cả lỗi (`967–995,1245–1256`); không khẳng định đường save ấy có rollback/publication của F05 Remove. |
| Trash / Trash selected (#55, `940–946,967–995,1278–1339`) | Root active thực + tất cả tab project mở từ `lib.rs:1917–1930`. Resolve ID record đích rồi kiểm mọi root phù hợp trước đổi bất kỳ flag; spelling mở trùng chặn, sau đó kiểm canonical các path mở/đã chọn thận trọng, từ chối alias hoặc path mở/đã chọn không xác minh được (record đóng đã mất được phép; không có root mở thì return sau kiểm trùng). Cả tập con phù hợp bị chặn giữ chưa trashed. Restore không cần guard root đóng. Chỉ flag metadata; kiểm path không phải CAS danh tính filesystem. |
| Remove from list… / Remove selected from list… (#50, `515–525,948–965,1062–1214`) | Một record đủ hoặc tập chọn thấy được không rỗng, kể cả Archive/Trash; không dòng ẩn, không bỏ qua một phần. Plan chủ động ràng buộc section/tag/search, record chính xác và ID chọn bulk. Từ chối edit đang mở hoặc yêu cầu cạnh tranh/mơ hồ trước preview; kiểm lại đúng view/vùng chọn/record và root mở khi yêu cầu/Confirm. Card active loại tác vụ dòng/bulk/edit cạnh tranh; số lượng + title/root và ID (8 định danh mỗi trang, cuộn; footer compact truy cập được) trước **Remove from list** / **Remove selected from list** hay Cancel/Esc. Không xóa file project hay recovery. |
| Publication registry đã kiểm (`crates/project/src/library.rs:308–354,389–440`) | `validate_removal` từ chối ID/path root library trùng, record hỏng/mất/đổi, yêu cầu trùng. Một candidate đã kiểm dưới lock store có sẵn, sync/rename file tạm; lỗi trước publication giữ bộ nhớ. Rename xong mà durability chưa xác minh thì nhận candidate đã publish, chỉ bỏ chọn record đó, báo mở lại / không lặp plan cũ; không báo sai không đổi/rollback. Không phải thay thế nguyên tử chung cho tác vụ metadata khác. |

Giữ đúng định danh filter, tên title/path/tag/record-ID truy cập được và thứ tự Recent; không mutate registry mới khi mở nhóm.
Ca regression tổng hợp đã có: `dashboard_trash_accesskit_guards_all_open_roots_without_changing_unrelated_records`,
`dashboard_bulk_remove_accesskit_filters_confirms_mixed_flags_and_keeps_files`,
`dashboard_remove_accesskit_guards_open_tabs_and_changed_preview`,
`dashboard_remove_accesskit_prepublication_failure_and_uncertain_keeps_exact_selection` và test footer VI compact.

### 8.3. Phân biệt PDF/compile/preflight hiện tại (F07/F01)

Input hiện tại **không phải** byte PDF đã chấp nhận: `lib.rs:2098–2160` giữ gate dirty, reference local/cleanup chờ,
trust và retex; lúc bắt đầu build lấy `session.pdf_source_fingerprint().ok()`. Chỉ khi build thành công,
mẫu đã lấy mới đi cùng candidate ghim. `crates/engine/src/pdf_fingerprint.rs:132–209` yêu cầu scan mới đủ
và root session + path file đã kiểm, main bắt buộc, xác minh config tùy chọn thật sự vắng, spelling/alias đã scan
và loại artifact; không fallback danh sách cache. Giữ policy nội dung file nhỏ (text/Other ≤2 MiB)
so với chỉ metadata. Lỗi không thể là mẫu khớp. `pdf_pane.rs:731–765` đặt theo đúng thứ tự ưu tiên: Unknown nếu không PDF đã chấp nhận; nếu có thì Outdated khi load/notice chờ;
nếu không thì Unverified nếu không từ build của session (kể cả nguồn dirty); chỉ sau đó với PDF build
trong session, Outdated nếu có tài liệu dirty; nếu không thì so hai mẫu đủ lúc build/hiện tại:
UpToDate khi cả hai mẫu thành công khớp, Outdated khi hai mẫu thành công khác nhau, và
InputsUnavailable khi thiếu mẫu lúc bắt đầu build hoặc lỗi mẫu nguồn hiện tại.
Lấy mẫu nguồn đã kiểm trên đường UI (debounce/định kỳ ở `shell.rs:1117–1140`); F03 #53 chỉ đo scan,
không phải độ trễ UI resume/fingerprint hay cold/slow/network I/O. Không khẳng định snapshot nguyên tử,
đủ input động hay filesystem native không phân biệt hoa/thường.

| Điểm vào, code hiện tại | Gate thực và ranh giới tác vụ |
|---|---|
| Load/Cancel/Retry (`pdf_pane.rs:238–262,493–601`; `pdf.rs:300–406,1894+`) | Một worker preview giới hạn; pin hiện tại và đúng generation chờ phải khớp kết quả + session dự định trước chấp nhận. Reading PDF…/Cancel PDF loading khi chờ, Retry PDF preview khi notice. Trang cũ đã chấp nhận có thể vẫn hiện (Showing the previous PDF preview); không promote kết quả chưa chấp nhận. Reset tương tác tài liệu lúc load/accept, giữ tùy chọn đọc. Poll cả khi pane ẩn; invalidate lúc cancel/release/quit. Không hứa ngắt parser/syscall bị chặn hay cap bộ nhớ decode. |
| Edit Find in PDF… (`shell.rs:183–186`), View Zoom/Fit/Present (`879–899`); toolbar PDF (`pdf_pane.rs:228–234`; `pdf.rs:885–1130`) | Opener Edit V → ShowPdf + open_search (toolbar hiện field Find in PDF khi đã mở, không opener độc lập thứ hai). Show PDF/log P; zoom menu/phím V, zoom/custom 25–400%, fit/preset/page toolbar cần trang đã chấp nhận nơi vẽ; invert toggle kể cả không trang, thumbnail/previous/next >1, Copy text trực tiếp cần có chọn và !compact; Annotate trực tiếp cần trang, !loading và !compact (compact = chiều rộng khả dụng <384 điểm logic). Khi compact cả hai tác vụ chuyển vào menu zoom nếu có trang, với gate vùng chọn / !loading tương ứng như cũ. Giữ cuộn menu zoom compact. Present V && pages>0 → start_presenting, có thể hiện trang cũ; không suy ánh xạ nguồn hiện tại chỉ vì trình chiếu. |
| Export PDF… / Export PDF (`shell.rs:92,414,1104`; `pdf_pane.rs:229,603–624,767–812`; `app_dialogs.rs:536–542`) | E của danh mục/toolbar chỉ là gate hiển thị rẻ; tác vụ cần `current_pdf_key()` (không chờ, file thực đã chấp nhận verify session, path + fingerprint nội dung). Refresh bằng chứng nguồn. Bất kỳ không UpToDate kể cả InputsUnavailable cần xác nhận export cũ chủ động với đúng display generation; kiểm lại generation, current key trước/sau picker, byte/digest thật. Save As đích chọn rõ, không alias file nguồn hay đích link cuối/FIFO/không thường, verify handle/tên đích trước truncate, guard permission, phát hiện đổi (`pdf_pane.rs:10–93`); overwrite chủ động hiện có, không phải export nguyên tử liên tiến trình chung. Không export byte chưa chấp nhận hay bỏ xác nhận trong alias. |
| Jump PDF to cursor / mũi tên divider / click inverse (`shell.rs:898–901`; `pdf_pane.rs:330–373,814–822,933–957`) | Menu hiện với P/L và UpToDate cache; divider thêm V, có SyncTeX và tab Preview. Handler `sync_ready` refresh đủ bằng chứng nguồn và verify file hiện tại; forward cần tài liệu active; inverse mở vị trí đã ánh xạ qua handler kiểm tra; không dùng generation cũ/lỗi/chưa xác minh/chờ. Không chỉ dùng V hay bỏ qua lỗi index/không record engine. |
| Presenter (`pdf_pane.rs:826–931`) | Chỉ viewport fullscreen riêng; điều hướng slide trên trang đã chấp nhận, Esc/đóng kết thúc. Notes/overlay cần presenting, không pending/notice, file đã chấp nhận từ build verify đúng đích, UpToDate, không dirty/revision mới/chưa ổn; clear khi invalidate. Không tính năng cửa sổ riêng mới, không notes hiện tại trên preview cũ. |
| Annotation và preflight local (`pdf_pane.rs:318–329,619–650,690–726`; `app_dialogs.rs:692–701,1527–1540`; `dialogs.rs:1742–1767`; `editor.rs:738–846`) | Draft annotation cần key file đã chấp nhận hiện tại, Save kiểm interaction generation/trang/current key; text cũ còn copy/cancel, không save vào PDF mới. Check for submission P chạy scan local hiện có, yêu cầu reload nếu file đã chấp nhận không còn verify và không load chờ, chỉ thêm cảnh báo PDF cũ khi `loaded_pdf.is_some() && pdf_freshness != UpToDate` (không phải chỉ Unknown khi chưa có PDF đã chấp nhận); phân tích dùng current key (không chứng minh nguồn mới), profile/kết quả worker/fingerprint khớp, không phân tích file chờ không hợp lệ. Không Submit xa hay chứng nhận. |

Có thể tham chiếu regression #52/#59 hiện có cho Cancel/Retry preview cũ, thay file cùng byte, annotation/selection cũ,
presenter notes và ScanLimit/config/load chờ (ví dụ `tests.rs:8237–8699`); test lại gate trên ứng viên alias thực,
gồm PDF nhận từ đĩa, dirty, Outdated, InputsUnavailable, file mất, cũ đã chấp nhận/load chờ/cancel,
thành công hiện tại và generation mới sau xác nhận.

### 8.4. History Back/caption, fallback native và điều kiện M1a

`lib.rs:2407–2472` mở History qua list; `window_chrome.rs:184–226` tích hợp vẽ đúng một Back to editor
cùng hàng caption. Back bật chỉ khi không lifecycle block, host live hay host chờ template, symbol, Settings,
About hoặc Shortcuts; flag spell/DOI editor cũ không bẫy Back. Caption có gate rộng riêng
`!lifecycle_blocked() && !dialog_open()`. Close đồng thời ưu tiên và yêu cầu Release::Quit, không thoát thẳng.
Fallback native chỉ vẽ Back inline (`history_view.rs:634–670`); Escape modal History thực dùng gate lifecycle/host live,
hủy label edit trước khi rời; Back chỉ bỏ view, không project/source. Giữ Timeline Snapshot now (nguồn đã lưu),
Refresh, All history/Labels, ID From/To ổn định, Compare/Refresh current source chủ động, label Save/Cancel và
Restore To snapshot với xác nhận ID chính xác (`history_view.rs:312–334,396–557`). Không Restore Current hay tự Save nguồn.

Vùng kéo trống thật loại Back và caption. `window_chrome.rs:28–109,136–153,228–275` giữ tích hợp Linux/Windows
không tiling đủ điều kiện với facts root viewport khả dụng; tùy chọn native, fallback macOS/không hỗ trợ và hành vi
maximized/fullscreen giữ nguyên. Tô gutter theme đã dành trước clip phần trong, giữ tám vùng resize không chồng;
chỉ kéo nút chính vùng trống thật để move, vùng mép dành để resize (không popup; `lib.rs:2483–2517` còn chặn resize
khi dialog/lifecycle/palette). Native close dùng Release::Quit/CancelClose; Gallery giữ chrome standalone.
`titlebar_history_*` và `history_escape_cancels_label_first_and_respects_modal` hiện có liên quan, không là bằng chứng OS native.

**M1a chưa triển khai và cần duyệt phạm vi riêng.** Dùng mục 7 và bản rà này làm ledger nghiệm thu:
trước tiên alias chỉ UI có tên qua handler đã kiểm hiện có, không thêm quyền hay tự mutate. Ưu tiên: phục hồi tới được
kể cả chưa có file active; đích New file chủ động (root vs thư mục), Compare/Reload file active sạch/draft;
local-library/discovery/import toàn cục đúng P/A và Typst; opener Git/setup/MCP, sample và Dashboard/Quit;
opener Comment, switch Code/Visual chính xác hiện có, semantic definition/references, SyncTeX và settings/toggle transient.
Giữ dòng cũ, File recovery, đường Dashboard/History và title/rail riêng. Không ID public/JSON/MCP mới chỉ để tìm alias;
giữ 22 ID ổn định và semantics bật hiện có. Yêu cầu tương đương click/phím/AccessKit của entry mới thật, test hủy/lỗi/disabled,
gồm F04/F05, F07/F01, History/modal có guard và regression sửa nguồn trên; bounds compact EN/VI và sở hữu phím.
M1b gom nhóm và ma trận route/native M2 vẫn về sau; không bỏ đường cũ chưa xác minh. Chỉ R1 cho điều hướng UI tương đương;
thay đổi lưu trữ/sửa nguồn/bảo mật cần R2 phạm vi riêng, quyền/xác nhận build, dependency/CI/release/chính sách bảo mật R3
chỉ người có thẩm quyền duyệt. Rà R0 này không cấp quyền nào trong số đó.


## 9. M1a-1 — đích Tệp tương đương (candidate local R1 có phạm vi)

Base đầu `2e5142754e5f6fe836318938612001140864e9f0` (#63); main base
chạy focused test thật `a1a5123b74ab28926dc8b5f636ac3bec0a587e65` (#64),
giữ bằng chứng VUX-0b1. §§1–8 là các audit lịch sử. Owner đã duyệt **chỉ alias M1a**; lát này không nhóm/bỏ
hàng cũ (M1b), không mở rộng catalog hay triển khai M1a-2. Đây là mô tả
candidate, không khẳng định đã merge hoặc nghiệm thu native.

| Đường hiện có (giữ nguyên) | Đích có tên bổ sung và gate chính xác | Cùng action / giới hạn |
|---|---|---|
| Tệp → Khôi phục thay đổi chưa lưu…; hint ở tệp active có draft | Thanh recovery workspace, chỉ hiện khi session đang mở có `pending_recovery_count() > 0`, không phụ thuộc tab active, rail Files hay PDF-only/Focus | Cùng `confirm(RecoverDrafts)` với Để sau, Khôi phục bản nháp thành sửa chưa lưu hoặc Bỏ bản nháp rõ ràng. Không scan dự án khác, không restore/discard chỉ vì mở prompt, không build/Save source ngầm. Session trống không có thanh draft. |
| Header Files + (Tệp mới); context tree thư mục/tệp → Tệp mới… | Tệp → Tệp mới ở gốc dự án… (P, không cần tab active) | Cùng form `TreeAction::NewFileIn("")` như header +, path project-relative ban đầu chỉnh được `new.tex` hoặc `new.typ`. Context thư mục cũ đã truyền path riêng (vd `sections/new.tex`); context tệp đang chọn truyền **thư mục cha của chính tệp đó**, không suy ra từ thư mục nhớ/focus hay tab active. Không thêm state chọn, tạo thư mục hoặc alias lặp trong menu cũ. Cancel không tạo gì; Create rõ ràng vẫn qua action đã check hiện có. |
| Tệp → So sánh tệp với ổ đĩa; Nạp lại tệp chưa chỉnh sửa từ ổ đĩa | Context tree tệp/⋮ ở tệp active → So sánh tệp mở với đĩa; Nạp lại tệp mở chưa sửa | Compare chỉ khi đúng hàng là tài liệu active (D), kể cả dirty/draft pending như trước; reload chỉ D && !dirty && !pending draft cho path đó. Tree action mang path hàng chọn và đối chiếu lại path active; reload check lại cùng predicate. Hàng không active bị disable kể cả khi tệp khác đang active. Không tự chuyển tab, reload ngầm, command path tổng quát hay mutation mới: cùng snapshot/dialog compare và handler reload sạch rõ ràng. Giữ nguyên lựa chọn conflict và check disk stale cũ. |

Menu Tệp thêm một hàng (23, Windows 22); thứ tự menu cấp trên khác và
hàng cũ giữ nguyên. Chỉ menu Tệp và menu context hàng tệp bị ảnh hưởng
dùng viewport cuộn có giới hạn (mẫu zoom PDF hiện có): vẫn đến hàng cũ
bằng cuộn chuột hoặc focus bàn phím/AT; thanh cuộn không đóng popup.
Không nhóm hay bỏ đường lệnh.
`palette::Command::ALL` 22 ID ổn định, dispatch JSON/MCP
và phím tắt không đổi. Triển khai trong `shell.rs`, `tree.rs` và helper popup dùng hẹp ở `components.rs`; không
đổi engine, action tạo tệp/confirm recovery đã check, registry, chính
sách persistence, đường ghi source hoặc quyền. Việc tăng cường
security/transaction giải conflict cũ, recovery toàn dự án ngoài
session đang mở, tạo thư mục và semantics chọn mới cần scope R2 riêng,
không hàm ý ở đây.

Regression candidate trong `tests_m1a.rs` chạy UI workspace thật, context
menu bằng chuột, focus/Enter/Click bàn phím/AccessKit và prompt cũ thật:
EN/VI mặc định path root vs folder cho LaTeX/Typst, không P/không D,
header + cũ, thư mục chọn khác tab active, reload sạch vs dirty/pending
disable, cùng snapshot compare, từ chối disk stale, dispatch hàng stale,
recovery Để sau không có tab active và Restore rõ ràng ở PDF-only. Test compact EN/VI còn cuộn chuột
đến hàng Quit cũ rồi cancel prompt dirty-release thật, bàn phím vòng từ
hàng enable đầu tới Quit, focus/click đuôi Tệp mới / Nhập tệp cũ trong
context active và chuột phải (không mở picker native).
Kiểm bytes dự án/config/registry tổng hợp và bản nháp pending qua
navigation/cancel và các action chỉ sửa buffer rõ ràng hiện có.
Focused test local serial/offline thực tế: **4/4 UI M1a pass**, gồm
scale hiệu dụng 125% và toàn bộ khoảng y target trong interaction rect
egui bị clip thật (Quit ban đầu bị clip, cuộn chuột/bàn phím đưa vào
vùng thấy được). Không giảm test hoặc thay bằng chỉ so ảnh. Filter exact
liên quan pass **30/30** (11 engine, 1 MCP, 18 UI gồm một test M1a chạy
lại; 29 test cũ riêng, tổng 33 test riêng ở hai lần). Clippy nghiêm ngặt
workspace all-target `--locked --offline -j1 -- -D warnings` pass.
Inventory phát hiện engine 372, project 37, UI 449 (bốn test mới), không
phải số full-gate pass. Không dùng GPU/update snapshot hay dữ liệu user.
Chờ full gate/CI; không khẳng định AT/window-manager native, IME,
toàn bộ matrix route hay nghiệm thu M2.


## 10. M1a-2 — chỉ đích vào từ Dashboard (candidate R1 có phạm vi)

Main `be68925b07f63a3509a45c464208d2134acbc54a` (PR65 đã merge M1a-1,
gồm menu Tệp/hàng tệp cuộn có giới hạn). Các mục trước ghi base lịch sử
tương ứng. Owner duyệt lát alias Dashboard này, không duyệt nhóm M1b
hoặc hành vi mới.

| Đích có tên mới | Gate và handler hiện có |
|---|---|
| Dashboard Tệp → Thoát | Cùng request lifecycle luôn khả dụng `DashboardAction::Quit` như Close integrated; app dispatch `request_release(Release::Quit)`, giữ guard dirty/feedback chưa lưu và lifecycle đang pending. Cancel không lưu, bỏ edit hay đóng dự án đang giữ. Giữ Tệp → Thoát ở editor và Close native/integrated. |
| Dashboard Chỉnh sửa → Thư viện tài liệu tham khảo cục bộ… | Enable **chỉ khi không có session dự án active**, lấy `OpenRoots.active.is_none()`, không suy từ nút Resume khả dụng hay tab editor active. Check lại `session.project().is_none() && !lifecycle_blocked()` khi dispatch, rồi dùng `open_local_references` cũ. Preference và preview tệp/thư mục chọn rõ ràng giữ handler đã kiểm, scope local trên máy. Lần mở đầu với state thư viện mới chỉ hiện vị trí đã nhớ, không tự đọc mẫu tệp; mở lại có thể hiện selection đã đọc mẫu trong bộ nhớ mà không đọc lại. Mục đã chọn khi không có dự án không có đích Add hay Undo reference khả dụng. Nếu Dashboard giữ một dự án (kể cả không tab hoặc record registry không khả dụng), hàng này disable; dùng đường entry editor cũ khi khả dụng. |

Chỉ alias dispatch UI nội bộ. Không ID public/JSON/MCP mới, scan/quyền
truy cập dự án/provider, ghi source/registry hoặc quyền mới. Menu
Dashboard ngắn giữ mọi hàng cũ; không lặp menu workflow hay nhóm lại.
Các đường có tên hiện có **không cần alias lặp**:

- Editor Chỉnh sửa → Thư viện tài liệu tham khảo cục bộ… (A), panel
  Bibliography và entry Settings đã mở cùng thư viện. Chèn → Tìm tài
  liệu tham khảo… (discovery), Nhập DOI…, Nhập từ Zotero… và Nhập tệp
  tài liệu tham khảo… là P, không yêu cầu PDF/tệp active, kể cả Typst
  như cũ. Picker cuối nhận RIS/CSL-JSON, **không phải tệp .bib**; preview
  .bib local thuộc thư viện, nhập tệp thường vào dự án thuộc Tệp. Giữ
  các quyết định Send/Connect/preview/Add riêng cũ; không tạo alias
  network/ghi source. Giữ gate Citation/Refresh và rail Bibliography
  của LaTeX.
- Editor Tệp → Quản lý phiên bản… (P) đã mở trạng thái Git; setup
  compiler có trong hai menu Help, Open sample trong hai menu Tệp và
  sidebar Dashboard, editor Dashboard và Dashboard Resume dùng
  release/navigation cũ. **Hoãn MCP trên Dashboard**: Editor Help →
  MCP server… đã mở dialog command/audit (A); tail audit cũ có giới
  hạn byte nhưng mở path chưa có xử lý checked no-follow/special-file
  cần quyết định hardening R2 riêng. Không thêm đường Dashboard,
  process, audit scope hay quyền.
- View → Review comments/Comments… đã mở Review/Manage (P), không
  phải Insert comment tức thì, Accept/Reject hay proposal; giữ vùng
  chọn và quyết định Review có guard. View → Symbol info, Go to
  definition, Find references giữ gate tệp active. Jump PDF to
  cursor giữ LaTeX/freshness current và check `sync_ready` thật;
  không thêm SyncTeX trên PDF cũ. Selector Code | Visual thật ở editor,
  Edit/rail Settings và toggle layout tạm đã có tên. Không đổi mode
  editor bị ẩn hay thêm setting persistence. Vấn đề reachability
  compact còn lại của menu cũ cần test/fix viewport riêng, không lặp
  đường lệnh.

Test local thật (`tests_m1a.rs`): compact EN/VI scale hiệu dụng 125%,
chuột/AT focus/Enter thật và bounds hit thực; Dashboard giữ dirty Quit
→ confirm cũ → Cancel/Escape, AT Click stale khi đang quyết định không
thay hay duyệt nó. Không có dự án, thư viện local hiện vị trí đã nhớ
và chờ preview rõ ràng; mục chọn thật không thể chọn bibliography
dự án. Navigation/cancel không đổi bytes dự án/source/registry/
preference. Dự án giữ lại không tab active và record tổng hợp giả
lập không khả dụng không dùng được alias kể cả Resume vắng mặt;
AT stale/disable không làm gì. Restore record fixture, Resume và
đường Editor Edit cũ vẫn mở thư viện. Test mới không dùng picker
native, dữ liệu user, model/network, compiler hay công bố source.
Source được chạy đúng `dc08ec72f0991dee9268c35dd362e7233e9c9dd4` pass
**6/6 M1a** (hai test Dashboard mới, bốn M1a-1 cũ) và **54/54 regression
exact liên quan** (1 Bib, 29 engine, 24 UI; 60 test riêng ở hai lượt),
offline và serial. Clippy nghiêm ngặt workspace all-target
`--locked --offline -j1 -- -D warnings` pass. Inventory phát hiện
engine 372, project 37, UI 451 (hai test mới), không phải số full-gate
pass. Không GPU/update golden; chờ full gate/CI; chưa khẳng định
nghiệm thu native AT/IME/window-manager hay M2.
