# Mô hình mối đe dọa và bất biến bảo mật

**English:** [SECURITY.en.md](SECURITY.en.md)

**Cập nhật:** 2026-12-25. Threat model của PHO Typeset, các bất biến phải giữ và nhóm abuse case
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
   Status external chỉ đọc/dedup không cấp quyền ghi, đánh dấu buffer dirty sạch hoặc thay
   baseline original. Không có cảnh báo không chứng minh disk đọc được hay an toàn ghi đè;
   guard Save/recovery/merge có kiểm hiện tại vẫn bắt buộc.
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
- **Cảnh báo external-change khi dirty (R2, 25/12/2026)**: phân biệt edit trong bộ nhớ
  với xung đột disk đọc được thật, không đổi Save hay nghĩa công khai
  `file.external_status.changed`. Không đọc file thêm, command, dependency hoặc quyền mới.
  Threat-check bốn câu hỏi:
  1. **Input:** source hiện tại, original đã lưu, buffer dirty, mẫu disk đã kiểm và
     flag JSON/identity thông báo là input không tin cậy. Edit local thường không được
     sinh hoặc chiếm thông báo xung đột external về sau.
  2. **Ranh giới:** dùng đúng một mẫu đọc bounded hiện có (kiểm file, canonical path
     khớp chính xác, giới hạn 8 MiB, UTF-8), `dirty_conflict` chỉ true khi dirty và
     cùng mẫu khác cả original lẫn buffer. Giữ `changed`, `deleted`, `unreadable`;
     path thiếu/không regular giữ phân loại deleted cũ; path là file nhưng canonical
     không khớp, lỗi đọc/UTF-8/quá lớn vẫn unreadable. Chỉ row dirty/changed đọc được với
     đủ flag bool hợp lệ và conflict false tường minh mới bỏ cảnh báo cũ; flag thiếu/hỏng/
     mâu thuẫn giữ fallback thận trọng. Giới hạn race canonical check-to-read, nhịp poll và
     reload có kiểm tab sạch giữ nguyên.
  3. **Dữ liệu:** xử lý status dirty chỉ đổi thông báo/dedup, không chỉnh source,
     original, revision hay trạng thái dirty; disk về baseline/converged xóa dedup
     không tự Save. Xung đột mới báo một lần, xóa dirty vẫn nhánh đầu độc lập,
     status lỗi/thiếu không xóa dedup đang có. Không cấp quyền Save/merge/recovery.
     Giữ Save chủ động có kiểm, xử lý snapshot stale và recovery hiện có.
  4. **Test:** regression-first red và engine/UI poll synthetic thật green gồm
     original vs edit dirty vs disk divergent/converged, toast vẽ thật và thông báo AT
     synthetic quan sát được, dedup/error status, reload tab sạch ẩn, xóa/lỗi UTF-8/
     quá lớn, thư mục/FIFO (Linux)/link gãy và symlink ra ngoài (Unix), Save stale,
     base recovery/merge. So buffer, dirty, revision, baseline và byte disk/sentinel
     chính xác theo từng ca. Regression safety và Search R0/R1 cũ giữ nguyên;
     fixture Search dirty disk không đổi không còn cảnh báo sai. Gate tích hợp
     local, review độc lập, duyệt maintainer và QA nền tảng native vẫn tách riêng.
     Xem [bằng chứng R2 external-warning](R2-EXTERNAL-WARNING.vi.md).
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
- **Completion Unicode (R2, 24/12/2026)**: text source hiện tại, con trỏ UI/JSON và
  gợi ý đã chọn là dữ liệu không tin cậy cho một thao tác sửa buffer. Con trỏ vào/ra đếm
  Unicode scalar, còn cả parser lệnh local và parser tham chiếu/đường dẫn trả khoảng byte
  UTF-8 chính xác. Trước khi sửa, kiểm gợi ý local đã chọn, byte offset con trỏ hợp lệ,
  lát UTF-8 và prefix chính xác; từ chối gợi ý ngoài phạm vi/cũ hoặc con trỏ ở giữa
  khóa tham chiếu/đường dẫn hay lệnh thay vì chèn vào phần đuôi không liên quan.
  Đối số đường dẫn một file TeX giữ dấu cách/phẩy bên trong và yêu cầu con trỏ trước
  ngoặc nhọn đóng hoặc cuối buffer; `\bibliography` nhiều file cũng cho phép dấu phẩy
  phân cách đường dẫn, còn dấu phẩy/khoảng trắng phân cách khóa tham chiếu không đổi.
  Completion lệnh và Typst `@` từ chối thận trọng hậu tố không ASCII liền kề, không là
  khoảng trắng (gồm dấu kết hợp), không mở rộng ngữ pháp token. Khi lỗi giữ nguyên
  buffer, original, cờ dirty và revision; completion thành công chỉ thay prefix đó
  trong buffer active (giữ chính sách Save/autosave thường và Undo UI hiện có, không thêm
  đường ghi, quyền, provider hay mạng). Regression engine JSON viết trước tái hiện panic
  biên byte cũ và chấp nhận sai con trỏ giữa token Unicode, rồi kiểm citation/label/input
  TeX (cả đường dẫn), reference/include Typst với dấu tiếng Việt, dấu cách không ASCII,
  tên file Unicode có dấu cách/phẩy bên trong, khóa bibliography dạng tổ hợp đang có
  hoặc lệnh có chữ/dấu kết hợp liền kề mơ hồ.
  Test AccessKit headless chọn gợi ý và Undo một bước trên cả hai backend Code hiện có;
  IME/AT native chưa kiểm chứng.
- **Góp ý**: đường dẫn và khoảng ký tự của góp ý nhập vào là dữ liệu không tin cậy. Thử đường
  dẫn tuyệt đối/traversal, tệp không thuộc đúng chỉ mục dự án, thay tệp đã lập chỉ mục bằng symlink
  hoặc FIFO, thay thư mục cha, khoảng UTF-8/ký tự không hợp lệ, đoạn trích rỗng/cũ/trùng lặp chồng
  lấn, đổi tệp giữa lúc xem và đi tới. Đọc/mở dùng cơ chế dựa trên handle thư mục không đi theo
  symlink hiện có, xác minh handle với đường dẫn hiện tại trước/sau khi đọc có giới hạn, ưu tiên
  buffer đang mở đã kiểm tra và kiểm tra lại nội dung trước khi mở tab. Đoạn dời chỉ được điều hướng
  khi khớp duy nhất; Apply hiện có buộc đoạn trích khớp chính xác, duy nhất và bản ghi đã lưu
  hiện hành không trùng. Panel chỉ đọc không gửi hay ghi nguồn. Mở thư mục dự án lần lượt từ gốc
  hệ thống tệp, không đi theo symlink/reparse; giữ handle tổ tiên trên Windows. Đọc tệp trạng thái
  chỉ từ vị trí cài đặt cục bộ hoặc tệp người dùng chọn, resolve thư mục cha được phép một lần rồi
  duyệt đường canonical không theo link, kiểm tra lại cha/handle trước và sau đọc có giới hạn.
  Test symlink/FIFO của tệp trạng thái, UTF-8/kích thước không hợp lệ và xoá góp ý cuối.
  Chấp nhận cục bộ giữ định danh thư mục dự án suốt phiên, ghi trạng thái Đang chờ đã kiểm
  tra trước một transaction chưa lưu, giữ đề xuất gốc và loại buffer khỏi tự lưu đến khi Lưu
  rõ ràng. Undo cần đúng receipt còn hiệu lực; lỗi khôi phục/metadata giữ đề xuất và báo chưa
  xác minh được, không tự suy đoán quyết định; trạng thái Đang chờ còn lại ngăn áp dụng lại.
  Từ chối và đối soát có xác nhận chỉ cập nhật metadata. Test quyết định
  hỏng, thư mục thật bị thay thế tại cùng đường dẫn, receipt cũ, lỗi lưu/checkpoint và symlink/FIFO
  của tệp khác; Chấp nhận/Undo không đọc lại nguồn không liên quan. Hai store và kiểm tra đường
  dẫn trên Unix không phải transaction nguyên tử liên tiến trình; QA Windows thật vẫn còn.
- **Git**: URL có `@` trong mật khẩu; đổi branch khi file bị sửa/xoá.
- **Lịch sử**: từ chối chụp thiếu dữ liệu (đọc nguồn lỗi/UTF-8 sai, chỉ mục cũ, alias,
  kích thước thô hoặc JSON vượt 64 MiB); kiểm tra toàn bộ đường dẫn tương đối của nguồn,
  từ chối tên trùng và tệp đích mất. Thử thay thư mục cha/tệp bằng symlink hoặc FIFO, va chạm
  fingerprint/thời gian, buffer dirty bị đổi trên đĩa, bản nháp chờ khôi phục, đích đổi trước khi
  ghi. Khôi phục cần bản sao mới đúng và đọc lại được, gồm buffer chưa lưu đã kiểm tra; stage
  toàn bộ đích hiện có trước khi ghi đè, kiểm lại byte, định danh và quyền từng tệp. Ghim định danh
  root dự án trong phiên để từ chối thư mục thật khác thay vào cùng đường dẫn. Nếu lỗi giữa chừng,
  báo phần đã ghi chắc chắn và đích không chắc chắn; chỉ buffer đã ghi chắc chắn mới được đánh dấu
  sạch. Stage dựa trên handle thư mục ở Unix, giữ handle thư mục không reparse ở Windows và kiểm
  sau exchange nơi hỗ trợ để giảm race; nơi không hỗ trợ exchange (gồm Windows) vẫn có thể có
  thay đổi tên tệp/nội dung giữa lần kiểm cuối và rename. Kiểm sau thay báo trạng thái chưa chắc
  chắn, không bảo đảm chống tiến trình ghi đồng thời. Không coi khôi phục cả dự án là atomic.
  Store nhãn lỗi hoặc đã đổi không được dùng làm quyền prune hay ghi đè nhãn khác.
  So sánh chỉ đọc theo ID History hoặc mẫu Nguồn hiện tại dùng cùng gốc đã kiểm tra và
  bộ đọc nguồn đầy đủ có giới hạn, gồm bộ đệm nguồn chưa lưu đã kiểm tra. Bên không khả
  dụng hoặc nháp chưa xử lý là lỗi, không phải bản chụp rỗng; đường dẫn vắng trong snapshot
  cũ không chứng minh thêm/xóa tệp. So sánh không ghi nguồn, history hay recovery và không
  tự restore: chỉ restore đúng bản chụp đã chọn sau xác nhận riêng. Test âm gồm thay thư
  mục thật cùng đường dẫn, symlink/FIFO, nháp/xung đột chưa lưu, snapshot không khả dụng
  và giới hạn hiển thị.
- **Thư viện tài liệu tham khảo cục bộ (R2-A)**: coi kết quả picker, metadata đã nhớ, tên tệp
  trực tiếp, nội dung .bib, khóa trích dẫn và chỉ mục dự án là không tin cậy. Nguồn là tệp/thư mục
  local được chọn rõ ràng, không phải quyền từ trường bibliography hay TOML dự án; vị trí đã
  nhớ hiển thị nhưng chưa mở đến khi có thao tác rõ ràng. Chỉ liệt kê tên .bib thường trực tiếp
  có giới hạn, chỉ đọc tệp được chọn bằng handle đã kiểm không theo link. Ghim thư mục đã chọn và định danh tệp picker chọn trực tiếp; bấm tên đã liệt kê lấy mẫu tệp thường hiện tại đã kiểm trong thư mục ghim. Từ chối
  symlink/reparse/FIFO, root/tệp thật bị thay, tên không an toàn/ADS/thiết bị/UNC, UTF-8 lỗi,
  mục malformed/quá cỡ/mơ hồ hay macro không hỗ trợ. Đọc mẫu mục thô, không viết lại/mở rộng.
  Chỉ lấy mẫu khóa trùng trong nguồn .bib có chỉ mục đã kiểm trên đĩa và buffer tương thích;
  recovery chờ, nguồn không khả dụng, đĩa cũ hay cú pháp không hỗ trợ không chứng minh vắng khóa.
  Không ghi nguồn/thư viện, tự nhập/lưu/biên dịch hay mạng. Chỉ lưu lựa chọn local có giới hạn
  trong thư mục state riêng trên máy đã kiểm, so đúng byte trước và công bố stage/đọc lại đã
  bảo vệ; state hỏng/bị đổi không cấp quyền ghi đè. Giới hạn race kiểm-đến-rename giống History
  ở nền tảng không có exchange; báo lưu metadata không chắc chắn, không tự thử lại.
  Không thay I/O ui.json chung. R2-B riêng phải được duyệt/triển khai, chứng minh nhập buffer-only
  mới có bảo vệ, khôi phục được và Save rõ ràng; chưa có thao tác đó ở đây.
- **Codec trao đổi góp ý (R2-1)**: chỉ JSON v2/legacy dạng byte chặt chẽ, có giới hạn;
  bắt buộc kiểu object, trường nullable v2 hiện diện, đường dẫn portable đúng nguyên văn,
  ID duy nhất, manifest được tham chiếu và đồ thị trả lời không chu trình/đúng giới hạn.
  Tính lại fingerprint SHA-256 chuẩn bằng primitive đã khóa phiên bản và duyệt riêng;
  ID dùng ngẫu nhiên OS đã duyệt, không xác thực người gửi. Bỏ metadata quyết định legacy
  nhập vào; mẫu nguồn cần đúng phiên bản và quote duy nhất theo scalar, không tự dời neo.
  Test tổng hợp gồm vector thiết kế, đổi định dạng/thứ tự, trường trùng/lạ/thiếu và mảng
  thay object, lỗi đường dẫn/đồ thị/revision/digest/giới hạn, cha/trạng thái/trả lời legacy,
  Unicode và quote lặp chồng lấn. Đợt này không truy cập tệp/dự án, merge, migrate store,
  sửa nguồn, thêm API giao tiếp hay thao tác UI; store/planner có bảo vệ và preview/xác
  nhận là các đợt R2 riêng tiếp theo.
- **Thêm tham khảo vào buffer cục bộ (R2-B)**: chỉ xác nhận mục mẫu chính xác đã đọc và đích
  .bib hiện có chỉ mục, tập metadata mới/đĩa và buffer chưa lưu đã kiểm, từ chối khóa trùng
  không phân biệt hoa thường ASCII, bí danh cùng tệp thư viện/đích, root/cha/tệp bị thay,
  input malformed/quá cỡ, recovery pending/dirty xung đột. Không tự ghi nguồn/build hay mạng.
  Công bố toàn bộ draft recovery riêng có giới hạn kèm cờ manual-reference trước khi sửa editor
  (gồm chính xác draft khác trước đó và thư mục state/byte kỳ vọng đã kiểm); khi không chắc chắn
  không đổi editor, giữ bản nháp có thể đã lưu để recovery rõ ràng. Autosave engine/UI bỏ bản
  nháp này, kể cả sau mở lại; autosave thường của tệp khác tiếp tục. Undo chỉ khi receipt còn
  sống chính xác không đổi và checkpoint rollback đã xác minh, không dựng lại receipt.
  Save rõ ràng đếm mỗi buffer .bib hiện tại đúng một lần, kiểm root, pin cha/tệp đích, byte gốc
  và định danh mẫu thư viện, thay đúng tệp thường hiện có qua công bố stage đã kiểm. Công bố nguồn đã xác minh khác với dọn recovery sau đó không chắc
  chắn; giữ nguồn sạch và cảnh báo, ngừng tự thử lại/build và giữ recovery cho khởi động lại.
  Khi bỏ draft, dựng lại projection đã kiểm sau khi bỏ buffer hoặc fail closed, hiện lỗi không
  giữ khóa cũ/fallback live chưa kiểm. Bản nháp
  khôi phục không giữ handle tệp thư viện ngoài: không tự mở lại, kiểm dự án/đích hiện tại và
  byte gốc, giữ tên hardlink ngoài nguyên vẹn bằng thay nguyên tử từng tệp. Không khẳng định
  định danh qua khởi động lại, nguyên tử toàn dự án hay bảo vệ tuyệt đối trước writer không hợp
  tác. Chặn build/save ngầm (gồm Build on Save cho tham khảo), đổi tên/xóa tệp chờ, ghi đè xung
  đột và thao tác xen kẽ không an toàn đến khi giải quyết rõ ràng. Test ép thay recovery/lỗi
  không chắc chắn sau công bố, crash recovery và Undo dirty đúng, đích/nguồn/chỉ mục cũ/bí danh
  và Save trùng, autosave tệp liên quan/khác, xác nhận headless thật. Lock/quarantine recovery
  thường và writer legacy ngoài hardening đọc/checkpoint có mục tiêu này; nghiệm thu recovery/
  rename native còn mở.
- **Envelope/planner góp ý riêng (R2-2)**: raw local v1 chặt chẽ khác bộ giải mã portable;
  giữ hàng local trùng, đúng quyết định/thứ tự cha và byte legacy trong backup không ghi
  đè đã xác minh trước nâng cấp rõ ràng. Load chỉ đọc. Kiểm định danh root dự án/thư mục
  riêng thật, tệp khóa recovery hiện tại đúng handle khóa đang giữ, byte/định danh/quyền
  state trước; giữ descriptor tệp đến đọc ghim cuối (chống tái dùng inode Unix; Windows
  chỉ thả ghim đích bổ sung trước thay tệp đã kiểm cuối). Stage/thay có giới hạn và đọc lại
  đã kiểm, không CAS toàn cục/nơi không exchange.
  Công bố chưa chắc chắn tiêu thụ plan, thử đọc lại đúng vị trí ghim và báo quan sát không
  khẳng định bền vững hay tự thử lại. Giữ mọi xung đột/lịch sử/tham chiếu receipt và bản ghi
  Pending/Accepted/Rejected local; so trường đã biết cùng tuple manifest path/hash/length
  chính xác, từ chối định danh xung đột/giới hạn, không merge một phần hay prune. Biến thể
  trả lời mới không tự tạo con lạc/đổi cha/quá sâu active; tombstone không hồi sinh khi replay.
  Test gồm migrate local trùng, tái dùng manifest sai độ dài, replay chuẩn, biến thể bảo vệ/
  xung đột, thay tệp/root/khóa thật cùng byte, symlink/FIFO, trùng/lỗi đọc lại backup và chưa
  chắc chắn sau công bố. Không ghi nguồn/recovery, thao tác migrate/import runtime, đổi caller
  legacy, endpoint API hay mạng; UI thật, phát hành gói xuất và bằng chứng nguồn live có bảo
  vệ thuộc R2-3.
- **Thao tác góp ý local (R2-3A)**: plan thuần chưa bật yêu cầu ID local ổn định
  và đầy đủ hàng hiện tại chính xác theo dự kiến cùng công bố toàn store đã kiểm.
  Mẫu rõ ràng kiểm digest/phạm vi/trích dẫn duy nhất UTF-8 có giới hạn, không cấp
  quyền đọc/sửa. Detached/sai phiên bản cần re-anchor rõ ràng; thao tác thường không
  sửa quyết định bảo vệ. Sửa enrollment tạo revision base trực tiếp, giữ cha/thứ
  tự trả lời bất biến, tổ hợp chưa phát hành bị thay thế, tombstone lá chỉ local
  và giới hạn không prune. Chuyển marker local có tên giữ status chia sẻ, core/
  trả lời và đề xuất; reopen local không phải Undo nguồn. Controller sau này
  phải kiểm nguồn có bảo vệ thật, receipt live chính xác, checkpoint rollback/Save
  và reconcile rõ ràng trước công bố chuyển trạng thái. Test gồm revision cũ cùng
  văn bản, ID ổn định trùng nội dung, nhánh bị thay giữ lại, ID/tombstone trả lời,
  nguồn detached/mơ hồ, quyết định local bảo vệ. Không bật runtime, I/O nguồn/
  recovery, dependency mới, API hay mạng.
- **Adapter góp ý local đã kiểm (R2-3B1)**: trình bày giữ đúng snapshot và preview
  upgrade/thao tác local một lần chưa bật; hủy không ghi, confirm kiểm lại cùng
  tệp ghim dù byte giống hệt, upgrade backup raw local qua publisher đã kiểm hiện
  có. ID hàng/trả lời/cha ổn định, đầy đủ hàng/state dự kiến, không lưu list chung.
  Chỉ mẫu anchor nguồn chọn rõ, đọc đã lưu indexed có giới hạn, so original live
  và text clean với đĩa đã lưu, từ chối recovery chờ/nguồn không an toàn, kiểm
  lại mẫu chính xác và dirty/baseline lúc confirm. Tối đa 8 MiB mỗi nguồn, 64 MiB
  công lấy mẫu tổng, không quét tệp rộng. Preview Pending chỉ công bố marker
  không apply lại và chặn References recovery có cờ chưa xử lý hoặc dọn recovery
  sau Save chưa xác minh kể cả trên tệp khác; công bố quyết định có tên khác phụ
  thuộc controller live sau
  này kiểm độc lập. Không ghi I/O nguồn/recovery, migration/UI v2 runtime, lệnh mới/
  mạng/dependency. Riêng siết guard Review Accept v1 hiện có bằng cùng điều kiện
  References chờ đầy đủ; kích hoạt Accept legacy thật trong test headless chặn cả
  hai trạng thái không live trước marker Pending và giữ đề xuất, nguồn, recovery. B2 phải bỏ preview khi đổi project/session và đổi mọi caller
  legacy nguyên tử trước khi bật upgrade (gồm receipt/checkpoint/Undo/Save rõ ràng).
- **Planner phát hành góp ý thuần (R2-3D1)**: chọn series/hàng/core/trả lời rõ ràng
  có cap theo state local trước chính xác; giữ mọi revision/composition không gửi,
  alias legacy và tombstone, không tự enroll/copy hay đổi quyết định local được bảo vệ.
  Chỉ enroll hàng local chưa bảo vệ rõ ràng mới gán ID wire mới không trùng và giữ
  provenance local cùng tuple nguồn detached/lịch sử chính xác. Mẫu cung cấp phải
  khớp tuple chọn, không tạo hoặc cấp quyền truy cập nguồn. Gói chuẩn chỉ gồm trường
  portable đã chọn, không thêm root/ID local riêng, quyết định, recovery hay cờ preview
  bỏ qua/chưa lưu. Stage receipt issued đúng trong cùng envelope; từ chối xung đột
  ID/payload/cap, retry receipt chính xác đã kiểm dựng lại byte giống hệt kể cả sau
  xóa local, không hồi sinh bản ghi. Chín test tổng hợp; không caller runtime, đọc/ghi
  nguồn/recovery, I/O đích, dependency hay mạng. D2 phải xác nhận lại state ghim/bằng
  chứng mới, kiểm công bố/load metadata trước xuất không ghi đè rõ ràng; không tự thử
  lại khi công bố chưa chắc chắn.
- **Preview nhập góp ý có bảo vệ (R2-3C1)**: preview engine dùng một lần, chưa bật;
  chỉ gói local được chọn rõ, giữ ghim thư mục/file thường trong suốt thao tác,
  giải mã nghiêm có cap trước lấy mẫu nguồn. Chọn đúng series/link/bản ghi legacy.
  Chỉ lấy mẫu tập con đường dẫn có chỉ mục được chọn rõ trong gói, kiểm tra
  live/disk/recovery theo B1, giữ ghim file/thư mục cha, tính chi phí kiểm tra
  literal/proof có cap. Metadata không khả dụng/detached không cấp quyền nguồn.
  Xác nhận kiểm tra lại đúng gói, store/root, identity/bằng chứng nguồn và plan
  tất định với cùng ID; cũ thì dừng, replay là no-op đã kiểm, không tự thử lại
  khi công bố chưa chắc chắn. Chỉ công bố metadata, không caller runtime,
  ghi nguồn/recovery hay mạng.
- **Preview/công bố xuất góp ý có bảo vệ (R2-3D2)**: selection store versioned và
  tên .json mới bên ngoài rõ ràng, chưa bật; ghim cha có thật đã kiểm, từ chối cây
  project/state riêng và mọi entry có sẵn không mở nó. Chọn chính xác D1 trước,
  mẫu tham chiếu chọn rõ tùy chọn qua C1 có cap, không tạo tuple giả; retry receipt
  issued đúng không đọc nguồn. Kiểm lại state/cha/tên chưa có/bằng chứng nguồn và
  plan tất định. Công bố metadata issued có kiểm và nạp lại cùng vị trí/receipt
  đúng trước mọi stage ngoài; không công bố ngoài nếu metadata chưa chắc chắn.
  Rename độc quyền không ghi đè, không fallback link/unlink, đọc byte có cap
  qua ghim cùng file. Tắt cleanup stage ngoài ngay khi tạo; báo tên ứng viên
  không khẳng định quyền sở hữu hiện tại. Kết quả receipt đã kiểm/file riêng,
  không ghi đè/xóa tên chưa chắc chắn hay thử lại mù; chưa chắc chắn không hàm ý
  file vắng. Kiểm tên nguồn đến rename vẫn có thể race kể cả Unix; đọc lại qua
  ghim thực tế báo lệch. Không CAS toàn cục/xuyên tiến trình, caller runtime, ghi
  nguồn/recovery, mạng hay dependency; stage History giữ nguyên.


- **Runtime góp ý local (R2-3B2)**: raw v1 mặc định tới preview upgrade rõ ràng
  dialog sạch và xác nhận một lần kèm backup raw đã kiểm. Object versioned không
  fallback ghi cả list legacy hoặc trao đổi v1; mọi kết quả modal/góp ý legacy
  mang thế hệ project/mode. Modal/sidebar/thao tác typed versioned giữ view
  hoặc preview ghim thật, ID hàng/trả lời ổn định, từ chối state cũ, bỏ handle khi
  Cancel/Escape sạch/đổi project. Trường dirty chặn chuyển/thao tác/release/đóng
  trừ khi lưu hay loại bỏ rõ ràng; Save một trường giữ draft khác chỉ theo đúng
  hàng ổn định dự kiến, nếu không chỉ sao chép. Input authored lỗi/cũ (kể cả
  legacy/AI) giữ chỉ đọc. Xuất legacy chỉ công bố tên tệp ngoài mới qua thư mục
  canonical có sẵn đã kiểm, từ chối định danh root app và root recovery cấu hình/
  ancestor riêng kể cả alias; không mkdir, dùng chung rename không ghi đè D2 và
  đọc lại byte qua ghim file thật; không link/unlink, không xóa tên chưa chắc chắn;
  không CAS toàn cục khi đổi thư mục/tên stage.
  Chỉ anchor chính xác
  chọn đã kiểm, lại kiểm nguồn đĩa/original/live có bảo vệ sau Pending, re-anchor/
  adopt rõ ràng, không auto-relocate hay thêm writer nguồn. Hai mode marker
  local dùng receipt live chính xác/checkpoint recovery/loại trừ autosave/
  Save rõ ràng/Undo hiện có và bước metadata bảo vệ có tên; không suy diễn nguồn
  đã lưu, cả hai chặn References chờ. Reconcile xác nhận riêng đúng snapshot;
  không fallback xuất không an toàn hoặc sửa nguồn khi thao tác metadata.
  Test headless upgrade/backup thật, state cũ, chọn trùng, acceptance/rollback/
  Save nguồn và chưa chắc chắn. Chưa trao đổi v2, mạng, dependency hay quyền
  tới C/D review riêng.
- **Runtime nhập góp ý portable (R2-3C2)**: chỉ Manage sạch đã upgrade,
  chọn gói chặt chẽ rõ ràng; chuyển snapshot store ghim chính xác hiện có
  vào C1 thay vì mở độc lập. Kiểm scope trong bộ nhớ không đọc mode qua
  đường state bị thay; snapshot typed ghim là quyền xác định mode. Pin selection/preview không clone trong slot
  thế hệ bị bỏ khi Cancel/Escape/đổi dự án. Liên kết chuỗi, sao chép/liên
  kết legacy từng digest mới và tập đường dẫn nguồn tham chiếu tùy chọn
  (mặc định không lấy mẫu). Hiển thị metadata dự kiến, xung đột giữ lại,
  quyết định local bảo vệ, khớp/lịch sử/dirty/không khả dụng/chưa lấy mẫu;
  phân trang và cuộn chi tiết không đổi định danh. Confirm kiểm lại C1
  chính xác một lần; lỗi cũ/chưa chắc chắn báo rõ, không retry hay fallback
  legacy. Replay idempotent, không đổi nguồn/checkpoint recovery/gói, tự lưu nguồn,
  neo lại, biên dịch, mạng, dependency hoặc quyền mới.
  Bằng chứng test AccessKit tổng hợp thật và adapter C1; QA native picker/
  nền tảng/AT vẫn mở.
- **Runtime xuất góp ý (R2-3D3)**: chỉ Manage versioned sạch, chuyển view ghim
  thực tế không clone qua picker path mới rõ, không probe mode chưa ghim. Guard
  generation/project/epoch/revision/acceptance sống trong RAM, chọn rõ chuỗi
  mới/có sẵn, hàng/core/reply/cha, không đăng ký/copy/union/flatten hay nguồn chọn
  ngầm. Preview byte portable chính xác theo trang và nhánh giữ bỏ qua, trạng
  thái mẫu dirty/lịch sử/detached/không khả dụng; không xuất quyết định riêng hay
  recovery/tệp nguồn. Confirm một lần qua D2 biên nhận đã kiểm trước file và
  đọc lại no-replace đã kiểm; phân biệt metadata chưa kiểm, biên nhận đã kiểm với
  file chưa công bố/chưa xác minh và tên stage chẩn đoán. Không cleanup tên lạ;
  retry rõ ràng biên nhận đúng mới kiểm sang tên ngoài hiện chưa tồn tại, cùng ID/nội dung,
  không đọc nguồn khi retry. Hủy/Escape/đổi project bỏ ghim. Không ghi nguồn/
  recovery, build, mạng, dependency, quyền hay fallback legacy; race tên D2/
  QA native còn mở.
- **Vòng đời khóa thư viện dự án (R2)**: chỉ sở hữu khóa không chặn tại đường
  riêng `projects.lock` hiện có sau khi lấy khóa thành công. Khi kết thúc vòng
  đời store (kể cả lỗi đọc registry), cố gắng mở khóa rõ ràng đúng descriptor
  đang giữ trước khi đóng thông thường. Descriptor sao chép/kế thừa ngắn lúc
  fork có thể giữ flock Unix sau khi store sở hữu đã đóng. Tranh chấp, tên
  khóa bị thay và lỗi đọc/lưu registry không đáng tin: lấy khóa thất bại không
  mở khóa; drop store không mở lại/xóa/mở khóa tệp khác tại cùng tên, không tự
  lưu metadata, không đụng nguồn project. Nếu mở khóa lỗi, vẫn đóng descriptor
  theo OS; WouldBlock lần sau vẫn là lỗi, không phải quyền bỏ qua khóa. Giữ
  chính sách thư mục, giới hạn registry và lưu atomic hiện có. Chỉ sửa vòng
  đời, không tuyên bố chống thay tên bởi bên ghi filesystem không hợp tác.
  Regression Unix tổng hợp tái hiện WouldBlock bằng mở lại store thật khi
  descriptor sao chép còn sống trước sửa; sau sửa kiểm tra độc quyền khi
  store sống, đóng descriptor của chủ cũ không mở khóa chủ mới, tên khóa bị
  đổi/thay vẫn do chủ riêng giữ. Lỗi đọc hỏng/lưu thất bại giữ byte và không
  bỏ độc quyền của chủ khác sớm. Regression UI mở lại registry hiện có kiểm
  main đã chọn lưu được, không lưu build trust. Cơ chế này liên quan lỗi
  tranh chấp khóa gián đoạn khi test song song, không khẳng định nguyên nhân
  của lần lỗi cụ thể; QA khóa nền tảng native vẫn mở.
- **Trash project đang mở trong thư viện (bổ sung R2 F04)**: session active và
  mọi tab đang mở không active dùng chung guard root F05 hiện có cho Trash một hay
  nhiều record. Chỉ tác động record được chọn đang hiện và áp dụng được theo policy
  cũ; ID cũ hoặc bất kỳ root bị chặn/chưa xác minh thì từ chối toàn bộ yêu cầu
  Trash đó trước khi đặt cờ metadata. Restore/Archive và Remove F05 vẫn độc lập.
  Threat-check bốn câu hỏi:
  1. **Input:** ID/root dòng registry, filter/lựa chọn đang hiện, root active và
     không active đang mở; tên/alias có thể thay đổi giữa frame UI và thao tác.
  2. **Ranh giới:** so khớp path root chính xác trước; chỉ canonicalize root
     record bị tác động và tên root mở. Từ chối alias root mở, spelling đã đổi
     hoặc path chưa xác minh, kể cả root mở đã biến mất. Record đóng bị thiếu
     vẫn hợp lệ khi không mơ hồ root mở. Không duyệt source, mạng hay đổi quyền;
     cùng quy tắc canonical thận trọng F05, không chứng minh chống race thay
     identity/tên không hợp tác.
  3. **Dữ liệu:** từ chối trước khi đổi cờ và lưu registry nếu root liên quan
     chưa xác minh; không tự đóng, Save hoặc Build, không xóa source, tệp/thư
     mục hay recovery. Giữ Trash chỉ metadata và xử lý lưu/lỗi registry cũ sau
     khi guard thành công.
  4. **Test:** kiểm trực tiếp toàn yêu cầu và thao tác dòng/bulk AccessKit thật
     với tab active/không active, lựa chọn hỗn hợp áp dụng được, alias bị thay
     và root mở không khả dụng trên Unix sau vẽ menu; so byte registry chính
     xác và fixture source/recovery, kiểm Trash record đóng và Archive/Restore
     record mở thành công. Filter `dashboard` của workspace chạy tuần tự local
     qua 27/27 test (gồm regression F05); Clippy workspace all-target strict qua.
     Vẫn cần gate đầy đủ đã duyệt và review độc lập; QA path/picker/AT native ba
     OS còn mở.
- **Xoá khỏi thư viện dự án (R2 F05)**: title, ID, root, filter đang hiện,
  lựa chọn, tab mở và lỗi registry là input không tin cậy cho xoá. Preview
  title/root/ID đúng theo trang và số lượng xác nhận rõ ràng cho xoá metadata
  một hay nhiều. Từ chối đích trùng/mơ hồ, bản ghi đầy đủ sai/đã đổi,
  filter/lựa chọn cũ, và mọi root đang active/mở được chọn (kể cả alias root
  đã kiểm; không xác minh root mở thì từ chối). Bản ghi thiếu vẫn đủ điều kiện
  nếu không mơ hồ root mở. Archive/Trash chỉ là trạng thái metadata, không
  cấp quyền xóa tệp; mọi bản ghi đang hiện dùng cùng policy xoá. Kiểm cả
  request trước dưới khóa ProjectStore đã lấy, dựng candidate đọc lại được
  có giới hạn, giữ thứ tự và bản ghi khác, ghi một lần theo thay thế registry
  atomic riêng hiện có. Lỗi trước rename giữ bản ghi trong RAM/lựa chọn hiện;
  lỗi create temp độc quyền không cấp quyền dọn tên đó. Rename thành công
  nhận candidate; lỗi mở/sync thư mục sau đó báo chưa xác minh độ bền,
  không báo disk không đổi hay cho retry plan cũ. Chỉ ngữ nghĩa khóa/rename
  local hợp tác, không tuyên bố CAS chống thay tên ác ý hay readback mới
  theo path. Không đổi tệp/thư mục dự án, nháp recovery hoặc nguồn; không
  dependency, quyền hay mạng. Test engine tổng hợp kiểm trùng/cũ/cap/lỗi
  trước công bố và cả lỗi open/sync sau rename. AccessKit thật kiểm hủy/
  xác nhận, hàng trộn/ẩn, tab active/không active đang mở, preview cũ, lỗi
  giữ/điều chỉnh lựa chọn và footer VI gọn. QA rename/sync native và bàn
  phím/AT vẫn mở.
- **Tải PDF F07 (R2)**: chỉ PDF công bố dự kiến của dự án hiện tại, identity
  tệp thường/cha thực tế và root session đã ghim trước đọc nội dung. Từ chối
  symlink/reparse, FIFO/thư mục, quá lớn (>256 MiB) hay tên tệp bị thay; đọc khối
  có giới hạn và SHA-256 trên renderer hiện có, mailbox tải mới nhất và channel
  lệnh/kết quả giới hạn. Inode mới cùng byte vẫn cũ. Chỉ generation/session
  hiện tại đã kiểm nhận trang/provenance; hủy/tải lại/thoát/đổi project bỏ kết
  quả cũ, không tạo thêm loader. PDF render trước đó ghi rõ là cũ, không khẳng
  định freshness; preflight/export cũ rõ ràng dùng bằng chứng tệp hiển thị đã
  kiểm. Save As kiểm byte nguồn chính xác trước mở handle đích tệp thường
  no-follow không truncate, từ chối alias nguồn thực tế, giới hạn mode tạo Unix
  bằng giao mode gốc ghim ∩ mode hiện tại cùng umask, siết mode đích có sẵn theo
  giao trước ghi. Kiểm lại đích/tên thực tế; không CAS đích tuyệt đối hay khẳng
  định ACL native. Selection/drag/search/nháp annotation và identity AT cũ không
  qua lần chấp nhận, Save annotation từ generation cũ bị từ chối. Notes/overlay
  Presenter cần provenance PDF build trong session đã chấp nhận còn current,
  không map preview cũ chờ qua SyncTeX mới. Không tự mutation nguồn/recovery,
  quyền/dependency mới, mạng hay build.
  Ranh giới còn lại: sửa cùng inode không hợp tác có thể race kiểm metadata;
  thay artifact trước pin preview ngoài bằng chứng pin. Report preflight đã mở
  vẫn có thể hiện bằng chứng trước đến khi mở lại (thao tác mới kiểm key hiện tại).
  Parser bên trong/syscall đọc bị kernel chặn không được ngắt hay sandbox,
  cap input không là cap bộ nhớ decode. QA guard/picker/AT native
  Windows/macOS/Linux còn mở.
- **Xóa hàng bảng (R2, sửa hẹp để giữ nguồn)**: engine tìm lại cell theo byte
  offset trên buffer hiện tại. Ghi span hàng thô từ lexer có sẵn và giới hạn
  dòng/kết thúc hàng trong thân bảng đó; chỉ chấp nhận ngoặc tùy chọn khoảng
  cách hàng rõ ràng trên cùng dòng và chỉ bỏ đúng hàng, khoảng trắng ngang tùy
  chọn và tối đa một LF/CRLF (hoặc dừng ở cuối thân). Không tìm newline/dấu đóng
  tùy chọn qua delimiter đóng môi trường. Với spacing, tìm dấu đầu tiên trong
  `]`, CR, LF và chỉ kiểm tùy chọn ngay đó, không scan phần còn lại của cả dòng
  cho mỗi hàng (tránh scan bậc hai khi gom nhiều hàng cùng dòng). Trước mỗi thao
  tác hàng dùng helper column-spec hiện có chỉ để tìm range ứng viên trước
  body_start; đếm brace thô chưa đủ. Từ chối comment/brace escape mơ hồ trước
  dấu đóng ứng viên, kể cả đối số width/position phía trước; lex header đã giới
  hạn, yêu cầu brace mở ứng viên depth 0 và brace đóng thật đầu tiên depth 1
  đúng cặp đó. Chỉ khoảng trắng ngang hoặc comment cuối header thực mới được
  theo sau cặp đó trước newline. Từ chối header
  thiếu/nhiều dòng hoặc chứa dữ liệu inline, hàng chung dòng, text theo sau cùng
  dòng mơ hồ, rule/comment riêng trộn vào span hàng, spacing chưa đóng/lỗi, hay
  chỉ còn một hàng dữ liệu. Giữ rule ngoài hàng đang chọn,
  delimiter môi trường và toàn bộ nguồn phía sau. Helper chèn hàng dùng chung
  cũng được giới hạn, không thêm thao tác mới.
  Threat-check: (1) byte TeX hiện tại, dấu kết hàng/spacing và cell offset không
  tin cậy; (2) slice UTF-8 đã kiểm trong thân bảng hiện tại, không truy cập file
  ngoài buffer hay ghi đĩa riêng; (3) chặn mất delimiter đóng, hàng/rule/ghi chú
  liền kề và nguồn phía sau, hoặc panic khi tùy chọn vượt thân; sửa thành công
  là một transaction undo hiện có, không tự Save/build; (4) test module kiểm
  Unicode, LF/CRLF/EOF, hàng cuối sát delimiter, spacing và ca âm lỗi/inline;
  test lệnh Session kiểm buffer/đĩa đúng, undo và revision không đổi khi bị
  từ chối. Test thêm cho 512 tùy chọn chung dòng, từ chối header nhiều dòng/có
  dữ liệu inline và brace đóng giả vì comment/escape (regression buffer/đĩa/
  revision Session), cùng comment cuối header hợp lệ. Đây không phải bằng chứng parser TeX tổng quát hay token định danh
  mới ràng buộc cell đã hiển thị trong dialog với buffer về sau; nguồn không hỗ trợ
  hoặc mơ hồ vẫn sửa được trong Code.
- **Bằng chứng nguồn F01 (R2):** yêu cầu scan input mới đầy đủ; từ chối
  ScanLimit/lỗi IO, thiếu main, config tùy chọn bị bỏ qua nhưng có thật, phạm vi
  artifact sai, tệp bắt buộc không đọc được/đã đổi hay lỗi timestamp. Dùng root
  session ghim và cha/tệp thường đã kiểm, không byte symlink/FIFO.
  Ưu tiên spelling scan chính xác; spelling khác hoa/thường cho main/config/
  artifact cần identity no-follow thật cùng chứng minh tên trực tiếp có cap,
  không case folding hay hardlink riêng chưa scan. Không thêm phạm vi nội dung.
  Giữ policy digest text/Other ≤2 MiB và metadata tệp lớn/binary, không hạ lỗi đọc thành
  metadata. Chỉ hai mẫu thành công khớp mới cho freshness current; mẫu thiếu
  có cảnh báo riêng, PDF chấp nhận trước vẫn hiện và Export cũ cần xác nhận.
  Không ánh xạ SyncTeX/Presenter current khi bằng chứng lỗi. Test nhắm vượt cap
  thật sau capture hợp lệ, thay tệp giữa scan/đọc/lỗi quyền, config thật sự
  vắng, hồi phục scan khớp và preview đang chờ. Focus PDF local 56/56 (4 ignore)
  và preflight 14/14 qua, gồm config/hardlink mới phân biệt hoa/thường thật và
  từ chối đọc; Clippy workspace all-target strict qua. Sau đó [PR59](https://github.com/pho-suite/typeset/pull/59)
  đã merge (full gate đúng head đã review 927 đạt/0 lỗi/12 ignore, cả hai CI SUCCESS).
  Nhánh filesystem không phân biệt hoa/thường dương tính còn chưa kiểm chứng.
  Giữ giới hạn policy input bỏ qua/động và chỉ metadata/race scan; lấy mẫu đã kiểm vẫn trên đường
  UI-thread, đo scan-only F03 không bao gồm. QA filesystem native không phân
  biệt hoa/thường còn mở. Không đọc path rộng, ghi nguồn/recovery, dependency,
  quyền hay mạng.
- **Môi trường math A2 được bảo vệ (bổ sung R2)**: sửa phạm vi vùng chọn rewrite
  đã duyệt nhận tên môi trường math literal hiện có và biến thể đúng một dấu sao,
  giữ nguyên span source đầy đủ và thứ tự. Dùng cùng bộ phân tích trước preview
  request, Check đề xuất và Apply chủ động; không đổi provider/xác nhận/config/
  secret, không tự chỉnh/lưu/build, gọi mạng hay dependency mới.
  Threat-check bốn câu hỏi:
  1. **Input:** source vùng chọn, marker môi trường hỏng/thiếu, comment, marker
     escape, ranh giới môi trường lồng, wrapper verbatim literal và đề xuất thay
     thế từ mô hình là input không tin cậy, kể cả thử xóa, đảo thứ tự, sửa công
     thức, che marker trong token khác hay làm công thức trơ.
  2. **Ranh giới:** chỉ dùng đoạn vùng chọn có giới hạn; so literal begin/end
     hỗ trợ (đúng một sao tùy chọn ở cuối), tag con cân bằng và thứ tự thực tế;
     từ chối marker hỏng, không khớp, end không có begin hoặc mơ hồ thay vì coi
     là prose. Quét marker độc lập từ chối span hỗ trợ bị token inline/citation
     nuốt, kể cả dấu dollar trong comment; từ chối thận trọng vùng chọn trộn math
     hỗ trợ với `\verb`/`\verb*` literal active hoặc begin/end dạng verbatim đã
     biết ngay cả khi có vẻ tách rời. Không đoán ranh giới verbatim riêng của
     package. Chỉ ngoại lệ lệnh trần trơ không có đối số ngoặc nhọn trong comment
     dòng đã xác minh hoặc vùng `\verb`/`\verb*` cùng dòng đóng rõ bằng dấu câu;
     vẫn kiểm mọi marker literal trong đó, từ chối math thực/có ngoặc hỏng và
     marker active bị thiếu; không để `%` literal trong vùng che code sau đó.
     Ngữ cảnh verbatim mơ hồ không cho ngoại lệ marker trần. Check dùng trần
     replacement Apply range 12.000 ký tự hiện có trước khi phân tích. Không trình thông dịch TeX/khai triển macro, duyệt cả tài
     liệu hay gọi tool. Giữ so khớp inline math/số/citation/label và Typst hiện có.
  3. **Dữ liệu:** span bảo vệ bị sửa, thiếu hoặc đảo thứ tự chặn Apply; giữ guard
     vùng chọn/path/draft chờ và transaction buffer chưa lưu. Đề xuất bị từ chối
     không đổi byte source, không tự Send/Apply/Save/Build. Vùng chọn nằm hoàn
     toàn trong môi trường math nhưng không có marker nào, hoặc ngữ cảnh liên quan
     ở ngoài đoạn chọn, nằm ngoài heuristic này; không khẳng định tương đương
     ngữ nghĩa.
  4. **Test:** parser local cho tên sao/nội dung/thứ tự, marker hỏng/không khớp/
     bị chia, tag lồng, end trong comment/escape, token chồng lấn, trộn verbatim
     và ví dụ marker trần trơ; Session preview/check/apply tổng hợp thật kiểm marker
     bị dấu dollar comment che, math active chuyển sang verbatim, marker trần active
     sau `%` literal và prose thường có ví dụ trơ. Giữ buffer, revision và đĩa nguyên
     trạng khi từ chối; áp trần kích thước hiện có và sửa chỉ prose đúng vẫn chưa lưu.
     Filter `rewrite` workspace-lib local chạy tuần tự qua 19/19 test (engine 15,
     UI 4), Clippy strict workspace all-target qua. Không gọi model/provider. Sau đó
     [PR58](https://github.com/pho-suite/typeset/pull/58) đã merge: head đúng được reviewer
     độc lập duyệt `43c4466e4ae3a8722dd139b17ba8dfcbb440241f`, full gate 937 đạt/0 lỗi/12 ignore
     (engine 372/372 đạt, project 36 đạt/1 ignore, UI 421 đạt/9 ignore), cả hai CI SUCCESS. Không khẳng định QA native/provider;
     lệnh tham chiếu khác và giới hạn lexical/ngữ cảnh ở trên vẫn là phạm vi riêng.
- **Store UI**: `ui.json`/`comments-*.json`/`snippets.json` là FIFO/symlink/hỏng/quá lớn.

## 5. Việc cần cải thiện đã biết (rút từ review 2026-12-17)

Các kiểm soát hẹp đã merge sau kiểm kê này: FAC1 publication đúng request/retire thao tác source và danh tính PDF/SyncTeX đã nhận (#114–125), FAC2 quyền raster cùng generation (#116/#123). Không chứng minh attestation toàn compiler, CAS liên tiến trình hay đóng mọi lỗ hổng lịch sử dưới đây. Chuẩn bị FAC0 test-only (#126/127) không cấp quyền tool: capture/benchmark thực tế NOT_RUN, guard UID0 nghiêm ngặt không đổi. Xem [kiểm kê hiện tại](ROADMAP-STATUS.vi.md).

Các điểm dưới đây chưa đạt bất biến ở mục 3 và cần regression test khi sửa:

Lỗi khoảng completion Unicode đã được xử lý bằng kiểm tra R2 tập trung và regression
ở mục 4 trên; không khẳng định các vấn đề parser/sửa nguồn khác hoặc nghiệm thu native đã xong.

- Metadata góp ý nhập vào có thể giữ đường dẫn không còn khả dụng dưới dạng dữ liệu không tin cậy.
  Panel góp ý và luồng đọc/đi tới/Apply cũ kiểm tra đúng chỉ mục và containment trước khi truy cập
  nguồn (`crates/engine/src/review_source.rs`); so lexical của `Project::contains` và chính sách
  `open_file` chung vẫn là vấn đề riêng. Quyết định cục bộ bằng transaction được bảo vệ như trên;
  nhập nhiều vòng, tính nguyên tử liên tiến trình và nghiệm thu desktop thật vẫn còn.
- A2 các lệnh tham chiếu khác (ví dụ `\vref`, `\nameref`), khai triển macro
  và vùng chọn nằm trong math không chứa marker nào vẫn ngoài heuristic vùng chọn
  (`rewrite.rs`); môi trường literal sao thuộc bổ sung phạm vi trên.
- Confirmation dialog giữ focus ở Cancel mỗi frame (`crates/ui-egui/src/dialogs.rs`).
- `setup::install_archive` không kiểm lại thư mục đích ngay trước khi thay; rollback nuốt lỗi.
- `build::stop_child` fallback giết chỉ leader khi thiếu `/bin/kill`; retex ghi PDF không atomic.
- MCP: audit log chỉ rotate lúc mở, tool name không escape, tool `build` lộ khi thiếu `--trust-project`,
  fallback `apply_write` có TOCTOU trên FS không hỗ trợ `RENAME_EXCHANGE`.
- `project`: `main` stale sau xoá/đổi tên; đọc config symlink; `main.typ` so hoa/thường.
- `history`: snapshot có nhãn không bị prune; `delete_file` bỏ buffer dirty; `recovery` trùng path.
- i18n: `relative_time` và lỗi engine còn tiếng Anh; `check-i18n.py` chỉ kiểm literal.
