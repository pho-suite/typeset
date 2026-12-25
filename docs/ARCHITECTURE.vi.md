# Kiến trúc PHO Typeset

**English:** [ARCHITECTURE.en.md](ARCHITECTURE.en.md)

**Cập nhật:** 2026-12-17. Crate, luồng dữ liệu, lưu trữ, bảo mật và các quyết định kiến trúc.
Phạm vi sản phẩm ở [PRODUCT.vi.md](PRODUCT.vi.md); quy tắc giao diện ở
[DESIGN-SYSTEM.vi.md](DESIGN-SYSTEM.vi.md); thư viện nền ở [LIBRARIES.vi.md](LIBRARIES.vi.md).

## 1. Nguyên tắc

1. **Local-first:** project là thư mục trên đĩa; không cần tài khoản.
2. **Toolchain ngoài:** `latexmk`/pdfLaTeX/XeLaTeX/LuaLaTeX và `typst` chạy như process riêng;
   không bundle hay link TeX Live, MiKTeX, MacTeX, Typst.
3. **Không `unsafe`:** `unsafe_code = "forbid"` cho cả workspace.
4. **Không tự xoá dữ liệu:** archive/trash là metadata; xoá file luôn là hành động riêng có xác nhận.
5. **Không lưu bí mật:** API key chỉ đọc từ biến môi trường, không ghi, không log.
6. **Không GPL/LGPL/AGPL** trong mã đọc hay link; không dùng TexLab.

## 2. Crate

```text
apps/
  pho-typeset/        vỏ eframe; gọi pho-typeset-ui-egui
  pho-typeset-cli/    build | retex | diagnose | bib | mcp | setup | version, --json, --trust-project, --timeout; Ctrl+C dừng build
crates/
  project/   thư mục project, tìm main, quét file, pho-typeset.toml, ProjectStore (projects.json)
  build/     dò toolchain, BuildPlan, staging → publish, chạy process, huỷ
  setup/     tải Typst/TinyTeX/biber khi máy thiếu: manifest ghim SHA-256, curl, giải nén an toàn
  log/       log TeX/BibTeX/Typst → Diagnostic, chồng file đang mở
  bib/       phân tích BibTeX/BibLaTeX, kiểm tra
  synctex/   phân tích SyncTeX, truy vấn xuôi/ngược (LaTeX)
  tex/       backend retex thử nghiệm (Unix-only): worker process, sandbox (Landlock trên Linux),
             không tải package, map diagnostic; CLI `retex` và UI File → Compile with retex
  mcp/       MCP qua stdio: read-only mặc định (project_info, list_files, search, diagnostics),
             opt-in preview/apply write và build cần xác nhận, roots fail-closed, audit tên tool
  engine/    Session, document, lệnh, lịch build, recovery, history, outline, tìm kiếm,
             gợi ý, chính tả, AI, nhập DOI/Zotero/RIS/CSL, nén zip
  ui-egui/   lib.rs (trạng thái app) + shell, editor, line_editor (editor Code mặc định), visual,
             visual_assets, pdf_pane, pdf, pdf_text, app_dialogs, ai_flow, thumbnails, bibliography,
             comments_store, snippets_store, completion, components, dashboard, designers, dialogs,
             diff, fonts, format, gallery, highlight, history_view, i18n, icons, lifecycle,
             math_preview, palette, perf, project_flow, project_search, search, settings,
             setup_view, snapshots, text_index, theme, tree, widgets, workspace, tests
```

Trong `Cargo.toml`, các crate upstream `craft-*` đặt bí danh `pho-*` (`pho-ui = { package =
"craft-ui", ... }`, `pho-pdf`, `pho-svg`, ...), nên mã dùng `pho_*`.

Phụ thuộc một chiều: `ui-egui → engine + {project, build, log, synctex, bib, page_validation,
pho-*}`; `engine → {project, build, setup, log, bib, synctex, tex, diffy}`; `setup → build`;
`mcp → {project, build, engine, log, diffy}`; `pho-typeset-tex → log + retex`; app desktop
(`apps/pho-typeset`) `→ ui-egui + tex`; CLI `→ project, build, setup, engine, log, bib, mcp, tex`.
`engine` không biết gì về UI; CLI và app desktop dùng chung `engine`. `pho-typeset-tex` không chỉ
do CLI gọi: engine giữ worker retex và gọi nó khi build, còn app desktop và CLI chỉ cài
`worker_entry` ở đầu `main` để tiến trình worker chạy lại chính binary đó.

## 3. Luồng chính

### 3.1. Mở project

Dashboard hoặc CLI → `Project::open` (tìm main, đọc `pho-typeset.toml`) → `Session::open_project`
→ mở file main, nạp outline/label/bibliography → `ProjectStore` cập nhật metadata.

Thứ tự tìm main: `pho-typeset.toml` → `--main` → `main.tex`/`main.typ` → file nguồn duy nhất.
Khoá trong `pho-typeset.toml`: `main`, `engine`, `output-dir`, `extra-args`, `shell-escape`, `typst-version`, `tex-version`. Các pin phiên bản tuỳ chọn được kiểm tra với trình biên dịch đã cài trước khi build; lệch phiên bản làm build thất bại kèm phiên bản yêu cầu và phiên bản phát hiện.

### 3.2. Soạn và lưu

Buffer `TextEdit` thuộc `Session`. Lưu khi `Ctrl+S` hoặc autosave (1,5 s sau phím cuối): ghi file
tạm cùng thư mục rồi rename; sau đó checkpoint recovery và chụp snapshot history. `Ctrl+S` và Save
All luôn chụp (Save All chụp một lần cho mọi file); autosave chỉ chụp khi đã qua
`AUTOSAVE_HISTORY_INTERVAL` (5 phút) từ lần chụp trước, để snapshot không đẩy nhau ra khỏi lịch sử.
Nếu file trên đĩa đã đổi kể từ khi mở, lưu bị từ chối (`SourceChanged`).

### 3.3. Build

`Session::build` → `BuildPlan` → (xác nhận tin cậy) → process ngoài ghi vào thư mục staging
`.pho-typeset-build-*` → publish PDF/log/SyncTeX tốt → phân tích log thành diagnostic.

- Chạy nền; build mới huỷ build đang chạy. PDF lỗi không thay bản tốt gần nhất.
- Mỗi lần dùng trình biên dịch ngoài tạo staging mới. TempDir của chính lượt build này tự dọn
  khi kết thúc bình thường, kể cả hủy. Không quét xóa thư mục bên cạnh đã tồn tại: tên, marker
  hay tuổi thư mục không chứng minh quyền sở hữu. Giữ lại staging còn sót do crash; chưa có
  cache build ngoài tái sử dụng được xác minh để xóa. Xem [FP3b](FP3B-FRESH-COMPILE.vi.md).
- `-shell-escape` chỉ khi project tin cậy và tự bật trong `pho-typeset.toml`.
- **retex (thử nghiệm, Unix-only; Linux trước):** `pho-typeset-cli retex` spawn worker process từ chính
  binary (gọi `worker_entry` đầu `main`), sandbox dự án, `Downloads::Never`, shell-escape tắt,
  timeout/cancel qua BuildHandle. Engine giữ worker trong `Session` để preamble snapshot sống
  giữa các build; đổi project thì worker bị bỏ vì sandbox gắn với root cũ. Chỉ ghi PDF/.synctex.gz
  khi không có diagnostic Error; log luôn ghi. UI bật bằng File → “Compile with retex
  (experimental)”; mặc định vẫn là toolchain ngoài và không có fallback ngầm.

### 3.4. PDF

Bytes PDF tốt nhất → worker `craft-pdf` (render + trích chữ hayro) → texture trang (trần 24),
thumbnail (trần 160) → canvas, tìm, chọn chữ, highlight SyncTeX.

### 3.5. Lệnh

UI và CLI gọi `Session::execute(id, params)` cho thao tác project/file/build/bib/history/AI. Các id
hiện có theo nhóm: `project.*` (open, info, file, outline, search, preflight,
replace_preview/apply, export_zip, import_zip), `file.*` (open, save, save_all, close, close_all,
insert, autosave, autosave_except, compare_disk, external_status, take_disk, keep_mine,
save_conflict_copy, merge_preview/apply, reload_clean), `project.file.*` (create, import, rename,
delete), `editor.*` (find, replace, replace_all, replace_range, complete, completions, definition,
rewrite.{preview,explain,poll,cancel,check,apply}), `edit.*` (undo_transaction, last_delta),
`build.*` (run, cancel), `diagnostic.*` (explain, ai.*), `bib.*`, `git.*` (status, init, commit,
branch, fetch/push/delete_remote_branch, network.poll/cancel), `history.*`, `recovery.*`,
`spell.*`, `tables.*`, `slides.*` (notes, overlays), `headings.*` (list, rename), `math.update`,
`graphics.*` (list, update), `semantic.*` (hover, definition, references), `toolchain.setup.*`,
`view.sync_forward|sync_inverse`, `document.stats`, `ai.*`. Gõ phím vào buffer chưa đi qua lệnh.

## 4. Lưu trữ

| Dữ liệu | Vị trí | Ghi chú |
|---|---|---|
| Nguồn | thư mục project | không bao giờ tự xoá |
| Cấu hình project | `pho-typeset.toml` | xem §3.1 |
| Registry dashboard | `<state>/pho-typeset/projects.json` | 0600, có khoá, ≤ 2 MiB |
| Bản nháp khôi phục | `<state>/pho-typeset/recovery/<hash>/` | 0700, mỗi bản ≤ 64 MiB |
| Lịch sử | `<state>/pho-typeset/history/<hash>/` | ≤ 50 snapshot không nhãn (snapshot có nhãn không bao giờ bị dọn), ≤ 64 MiB mỗi loại cho nguồn thô và JSON; kiểm tra bản sao trước khôi phục từng tệp |
| Từ điển chính tả | `<state>/pho-typeset/spell-ignore.txt` | 0600 |
| Cài đặt UI | `<state>/pho-typeset/ui.json` | theme, ngôn ngữ, layout, autosave, font… |
| Cài đặt/khoá AI | chỉ trong bộ nhớ | khoá từ env |
| Output build | thư mục project (hoặc `output-dir`) | app bỏ qua khi quét |

`<state>` là thư mục state theo người dùng của hệ điều hành. Không đọc dữ liệu dưới id cũ.

## 5. Bảo mật

- Mở project không cấp quyền build; build cần xác nhận (desktop) hoặc `--trust-project` (CLI).
  Xác nhận không phải sandbox: TeX/Typst vẫn đọc/ghi file và Typst có thể dùng mạng.
- Mọi đường dẫn thao tác file được kiểm tra nằm trong root; nhập file chặn thoát thư mục và ghi đè.
- Mạng chỉ khi người dùng yêu cầu: DOI (Crossref), Zotero (localhost), AI, Git fetch/push,
  cài trình biên dịch ([TOOLCHAIN-SETUP.vi.md](TOOLCHAIN-SETUP.vi.md)); luôn hiện request trước.
  MCP qua stdio mặc định read-only; write/build cần flag tường minh, xác nhận và roots fail-closed.
- Giới hạn kích thước khi đọc file (8 MiB/file), tìm kiếm, PDF, phản hồi AI.

## 6. Kiểm thử

- `cargo test --workspace` — đơn vị, UI headless (AccessKit tree, phím, click) và snapshot render
  bằng wgpu (`crates/ui-egui/tests/snapshots/`; bỏ qua nếu máy không có Vulkan).
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`.
- `scripts/ui-check.sh` — chặn màu thô ngoài `theme.rs`, rồi fmt/clippy/test (chạy trong CI).
- Build mẫu với TeX/Typst cục bộ: xem lệnh trong `CLAUDE.md`.

## 7. Quyết định

| ID | Quyết định | Lý do |
|---|---|---|
| A1 | TeX/Typst là process ngoài | Tương thích tối đa, không đóng gói engine |
| A2 | `ProjectStore` chỉ giữ metadata | Archive/trash an toàn |
| A9 | Guard khóa registry chỉ sở hữu descriptor lấy khóa thành công và mở khóa rõ ràng khi drop | Giữ độc quyền khi hoạt động; tránh descriptor kế thừa ngắn giữ khóa cũ sau khi store đóng, không xóa hay mở khóa tên thay thế |
| A10 | Xoá một/nhiều khỏi thư viện dùng xác nhận bản ghi đang hiện chính xác và thay thế candidate metadata có giới hạn một lần | Không xoá ẩn/dự án đang mở hay cập nhật metadata một phần; phân biệt đã công bố chưa sync với lỗi trước công bố, không xoá nguồn/recovery |
| A11 | FP3a sao chép nguồn đã lưu (Linux) qua inventory giới hạn, descriptor, staging độc quyền và NOREPLACE | Xem trước/xác nhận local; không ghi đè, xoá dữ liệu chưa chắc chắn, kế thừa trust hay tự mở/build; [phạm vi và giới hạn](FP3A-PROJECT-COPY.vi.md) |
| A3 | Lịch sử là snapshot cục bộ | Đơn giản, không cần git/cloud |
| A4 | UI trên egui fork + `craft-ui`; editor và canvas PDF tự vẽ | craft-ui không có editor LaTeX hay canvas PDF |
| A5 | PDF bằng `craft-pdf`/hayro | Cùng bộ thư viện craft-libs; trích chữ không cần công cụ ngoài |
| A6 | AI opt-in qua `curl`, adapter trong app | Không gửi mặc định; chuyển sang lớp AI dùng chung (`craft-ai-core`) khi pin được |
| A8 | Tải Typst/TinyTeX bản chính thức theo yêu cầu, SHA-256 ghim trong mã | Máy thiếu trình biên dịch vẫn build được mà không đóng gói chúng |
| A7 | Không cloud/realtime; Visual là dạng chiếu rich-text ngữ nghĩa của mã nguồn, không phải mô hình tài liệu riêng | Phạm vi chốt 2026-11-27, WYSIWYG 2026-12-18, hợp nhất Code/Visual 2026-12-24 |

## 8. Nợ kỹ thuật

- `ui-egui/src/lib.rs` còn ~2.314 dòng (trạng thái app, vòng đời project, lệnh). Đã tách, không
  đổi hành vi: `shell.rs`, `editor.rs`, `pdf_pane.rs`, `bibliography.rs`, `tree.rs`, `tests.rs`,
  `app_dialogs.rs` (xác nhận, máy chủ hộp thoại, Settings), `ai_flow.rs` (viết lại vùng chọn, giải
  thích lỗi), `lifecycle.rs`, `project_flow.rs`, `settings.rs`, `workspace.rs`, `designers.rs`,
  `math_preview.rs`, `gallery.rs`, `perf.rs`, `comments_store.rs`, `snippets_store.rs`,
  `project_search.rs`, `text_index.rs`, `line_editor.rs` và `thumbnails.rs`.
- Editor là một `TextEdit` egui trên galley ghép từ từng dòng (`highlight::Cache::line_galley`):
  một phím chỉ tô màu và layout lại dòng bị sửa. Frame gõ với 5.000 dòng: median ~3,5 ms, p95
  ~5 ms; phần còn lại là `TextEdit` chép cả buffer mỗi phím (UI-PLAN P2b). Spike
  `line_editor.rs` là mặc định cho Code (gõ ~1,5 ms; `--text-edit` quay lại TextEdit), và chế độ
  Visual luôn chạy trên nó, với `visual.rs` định dạng các dòng ngoài con trỏ và gập khối
  (preamble, công thức, bảng, hình); `visual_assets.rs` dựng ảnh công thức (TeX, sau khi cho phép
  build) và hình (PNG/PDF trong thư mục dự án) trên luồng riêng.
- craft-libs: mọi crate (UI, host, window, `craft-pdf` và các patch hayro/vello) ở một rev
  `39c7c75` từ 2026-11-29 (trước đó `craft-pdf` ở `33be356`; cùng phiên bản hayro/vello, không cần
  tải thêm).
- Chính tả phụ thuộc `aspell`; command catalog nằm ở `engine::commands()`/palette UI, MCP ở
  `crates/mcp`. Lớp chữ PDF cho trình đọc màn hình là từng dòng (Paragraph) có vị trí; chọn chữ và
  điều hướng bằng bàn phím nằm trong `pdf_text.rs`/`pdf.rs`.
