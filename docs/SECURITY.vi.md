# Mô hình mối đe dọa và bất biến bảo mật

**English:** [SECURITY.en.md](SECURITY.en.md)

**Cập nhật:** 2026-12-17. Threat model của PHO Typeset, các bất biến phải giữ và nhóm abuse case
để test. Quy trình làm việc ở [SECURE-SDLC.vi.md](SECURE-SDLC.vi.md); báo lỗi bảo mật ở
[`SECURITY.md`](../SECURITY.md) (tiếng Anh). Kiến trúc và luồng dữ liệu ở
[ARCHITECTURE.vi.md](ARCHITECTURE.vi.md).

## 1. Giả định

- Người dùng chạy app trên máy của chính họ; dữ liệu local-first, không tài khoản, không server.
- Project, file được mở, file import (`.bib`, log, SyncTeX, comments, templates, CSV, ZIP), phản hồi
  AI và yêu cầu MCP từ client bên ngoài đều là **dữ liệu không tin cậy**.
- TeX/Typst/biber là chương trình ngoài: khi người dùng đã duyệt tin cậy và bấm build, chúng có
  quyền đọc/ghi file và Typst có thể dùng mạng. Phê duyệt không phải sandbox.
- Agent viết code (AI) là contributor không tin cậy: quyền tối thiểu, mọi thay đổi qua gate máy
  và human duyệt.

## 2. Bề mặt mối đe dọa

| Bề mặt | Mối đe dọa chính | Kiểm soát bắt buộc |
|---|---|---|
| File/project (`crates/project`, `engine`, `ui-egui` store) | path traversal, symlink, FIFO, TOCTOU, ghi đè ngoài project, mất dữ liệu | một helper containment duy nhất (canonicalize + bỏ symlink), atomic write, size cap, kiểm lại trước khi rename, không đọc blocking trên UI thread |
| Tiến trình ngoài (`crates/build`, `setup`, `tex`) | argument/command injection, huỷ không giết cây tiến trình, tải file giả mạo | process group + kill cả nhóm, argv tách rời (không shell), SHA-256/size ghim trong manifest, unpack tar entry-by-entry, cài atomic, sandbox retex (Landlock), `-shell-escape` chỉ khi tin cậy + opt-in |
| Parser đầu vào không tin cậy (`log`, `bib`, `synctex`, `tex_lexer`, `zipread`, `comments_store`, `tables`, `completion`) | panic biên UTF-8, byte/char offset lẫn, vòng lặp, zip slip, trùng tên trên FS phân biệt hoa/thường | offset có đơn vị rõ ràng, trả `Result` thay vì panic, giới hạn kích thước/số mục/độ sâu, test âm tính + fuzz |
| MCP (`crates/mcp`) | ghi file ngoài project, token stale, quyền build, roots, audit log phình/giả mạo | read-only mặc định, `--allow-write` cần preview + token kiểm lại nguyên tử, `--allow-build` **và** `--trust-project` mới có tool `build`, `confirm=true`, roots fail-closed, audit log escape + rotate |
| AI opt-in (`engine/ai.rs`, `ui-egui/ai_flow.rs`) | rò rỉ key/nội dung, config injection, áp dụng sửa đổi sai | key từ env hoặc OS keychain khi opt-in, không lưu trong project/`ui.json`/log, curl `-q` + config 0600, strip env key, chỉ gửi sau preview + Send, A1 không áp dụng, A2 kiểm số/math/citation/label trước Apply |
| Git (`engine/git.rs`, `ui-egui`) | lộ credential trong output, chạy lệnh ngoài ý muốn | remote redaction, fetch/push/xoá remote branch luôn xác nhận, không lưu credential |
| UI/a11y | focus kẹt, chuỗi chưa dịch, mất draft | AccessKit test, `ui-check.sh`, i18n check, recovery draft local, không xoá file nếu không xác nhận |
| Supply chain | license cấm (GPL/LGPL/AGPL), rev trôi, CVE | rev craft-libs/egui/winit ghim, `deny.toml` + `cargo deny check` trong CI, `scripts/third-party-licenses.py`, đổi pin là PR riêng |

## 3. Bất biến (invariant)

1. Không `unsafe` (`unsafe_code = "forbid"` ở workspace và đầu crate).
2. Không lưu/log bí mật trong project, file cài đặt hay log; key AI lấy từ biến môi trường hoặc OS keychain khi người dùng bật opt-in.
3. Không tự xoá dữ liệu người dùng: archive/trash là metadata; xoá/ghi đè phải xác nhận; mọi ghi
   file atomic; file đĩa đổi từ bên ngoài thì từ chối ghi đè (`SourceChanged`).
4. Mọi đường dẫn từ dữ liệu không tin cậy phải nằm trong project root sau canonicalize, và file
   symlink không được coi là file trong project.
5. Mạng chỉ khi người dùng yêu cầu và đã xem request (DOI, Zotero, AI, Git, tải compiler).
6. Mọi tiến trình con chạy trong process group riêng; Cancel/timeout phải giết cả nhóm.
7. Mọi đầu vào có giới hạn (file ≤ 8 MiB, search/response/AI/import/audit log có trần).
8. Không GPL/LGPL/AGPL trong mã đọc/link (dual-license có nhánh MIT/Apache được phép).
9. Không bundle/link TeX Live, MiKTeX, MacTeX, Typst; không dùng TexLab.
10. Thay đổi hành vi UI phải qua ratchet của `scripts/ui-check.sh` và có chuỗi i18n.

## 4. Abuse case theo bề mặt (phải có test âm tính khi động vào)

- **Project/IO**: tên có `..`/đường dẫn tuyệt đối; symlink trỏ ra ngoài; file bị thay bằng symlink
  hoặc FIFO sau scan; file lớn lên giữa metadata và đọc; `pho-typeset.toml` là symlink; main bị
  xoá/đổi tên; ZIP có entry `../`, trùng tên khác hoa/thường, tên thiết bị Windows.
- **Build/cancel**: cancel/timeout khi tiến trình con (latexmk → pdflatex, tlmgr → perl) đang chạy;
  đường dẫn không có `/bin/kill`; publish thất bại khi PDF đang mở; SyncTeX/PDF không khớp phiên bản.
- **Setup**: thư mục đích bị người khác tạo trong lúc tải; checksum/size sai; archive có entry
  thoát thư mục; hỏng giữa lúc thay bản cài cũ; huỷ giữa tải/giải nén; file mồi tên giống marker.
- **MCP**: thiếu root/cập nhật roots; `--allow-build` không `--trust-project`; `confirm=false`;
  token cũ sau khi file đổi; file > 1 MiB hoặc lớn lên trong lúc ghi; tool name có newline; log
  audit vượt 1 MiB; id phản hồi khổng lồ.
- **AI**: thiếu key; base URL `http` không phải localhost; control char/newline trong URL; huỷ giữa
  request; selection thay đổi giữa preview và apply; A2 sửa số/công thức (`align*`, `equation*`,
  `\vref`, `\nameref`) hoặc citation/label.
- **Parser**: UTF-8 nhiều byte trước/sau ví dụ completion, citation; bảng lỗi `\\[`, `\n` thiếu;
  log có `Warning:` trong dòng nguồn, biber `WARN -`; `.bib` thiếu `}`, `@string`, `@booklet`;
  SyncTeX thiếu record/record sau Content; comment import có `file` ngoài project.
- **Git**: URL có `@` trong mật khẩu; đổi branch khi file bị sửa/xoá.
- **Store UI**: `ui.json`/`comments-*.json`/`snippets.json` là FIFO/symlink/hỏng/quá lớn.

## 5. Việc cần cải thiện đã biết (rút từ review 2026-12-17)

Các điểm dưới đây chưa đạt bất biến ở mục 3 và cần regression test khi sửa:

- `completion::reference` trả char offset nhưng `Session::complete` dùng byte offset; cộng 1 byte thay
  vì `len_utf8()` khi cắt sau dấu cách không ASCII (`crates/engine/src/completion.rs`).
- Import comments không kiểm containment (`crates/ui-egui/src/app_dialogs.rs`,
  `comments_store.rs`); `Project::contains` chỉ so lexical; `open_file` chỉ kiểm khi có recovery.
- A2 protected-token thiếu môi trường math có `*` và lệnh tham chiếu khác (`rewrite.rs`).
- Confirmation dialog giữ focus ở Cancel mỗi frame (`crates/ui-egui/src/dialogs.rs`).
- `tables::delete_row` xoá tới `\n` kế tiếp có thể nuốt `\end{tabular}`.
- `setup::install_archive` không kiểm lại thư mục đích ngay trước khi thay; rollback nuốt lỗi.
- `build::stop_child` fallback giết chỉ leader khi thiếu `/bin/kill`; retex ghi PDF không atomic.
- MCP: audit log chỉ rotate lúc mở, tool name không escape, tool `build` lộ khi thiếu `--trust-project`,
  fallback `apply_write` có TOCTOU trên FS không hỗ trợ `RENAME_EXCHANGE`.
- `project`: `main` stale sau xoá/đổi tên; đọc config symlink; `main.typ` so hoa/thường.
- `history`: snapshot có nhãn không bị prune; `delete_file` bỏ buffer dirty; `recovery` trùng path.
- i18n: `relative_time` và lỗi engine còn tiếng Anh; `check-i18n.py` chỉ kiểm literal.
