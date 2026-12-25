# M1b-2 — Menu Chèn, Xem, Định dạng và Trợ giúp gọn (ứng viên R1)

[English](M1B-OTHER-MENUS.en.md) · [Tệp/Sửa](M1B-FILE-EDIT.vi.md) · [Baseline trước](VUX0B-ROOT-MENU.vi.md) · [Sổ lệnh](OVERLEAF-MENU-LEDGER.vi.md)

**Phạm vi:** giữ sáu menu gốc, pane bo góc tách biệt, màu logo, mọi lệnh và phím tắt hiện có. Nhánh con M1b-1 không đổi dispatch File/Edit, Dashboard, nút Layout trên cùng, toolbar editor/PDF hay 22 ID công khai. Không thêm dependency, provider, quyền hoặc lệnh.

| Menu | Thao tác trực tiếp | Nhóm một cấp |
|---|---|---|
| Insert (LaTeX, 17 lệnh) | Citation…, Link, Cross reference, Snippets…, Symbol… | References: Refresh bibliography, Find references…, Import DOI…, Import from Zotero…, Import bibliography file…; Math: Math, Equation, Equation designer…; Figure & Table: Figure, Table, Figure designer…, Table designer… |
| Insert (Typst, 11 lệnh) | Math, Link, Cross reference, Figure, Table, Equation, Snippets… | References: tìm tham chiếu và ba đường nhập cũ (không có Refresh bibliography) |
| View | Command palette…, Vim keys, Present | Language (hai tên ngôn ngữ tự gọi); Theme (System/Light/Dark); Editor tools (Symbol info, Table cells…, Headings…, Go to definition, Find references semantic); Review (Review comments, Comments…); Layout (handler dùng chung với Layout trên cùng); PDF zoom & navigation (Zoom in/out, Fit width, Jump PDF to cursor) |
| Format (15 LaTeX / 12 Typst) | Bold, Italics, Bullet list, Numbered list, tăng/giảm thụt lề | Styles (Normal tới Subparagraph); Alignment (Center, Flush left, Flush right riêng LaTeX) |
| Help (4 lệnh) | Install compilers…, MCP server…, Keyboard shortcuts, About PHO Typeset | Không có |

View giữ 28 lệnh không phải Typst / 27 Typst khi có project và hỗ trợ chrome tích hợp. Không có tab active vẫn giữ project, khóa lệnh yêu cầu tài liệu đúng như trước. Không có project hoặc title bar không đủ điều kiện giữ đúng các hàng có điều kiện. Find references semantic khác tìm tham chiếu References. Citation vẫn yêu cầu tài liệu active và bibliography có mục; các đường nhập/tìm tham chiếu vẫn yêu cầu project. Insert nhanh vẫn hiển thị bật nhưng handler giữ guard tài liệu; Figure Designer cần project và preview Equation Designer cần build trust. Format chỉ cho điều hướng category khi không có tài liệu; mọi thao tác chỉnh sửa bị khóa. Present vẫn yêu cầu trang PDF; Zoom theo predicate palette cũ; SyncTeX vẫn phải PDF current và kiểm tra trong handler cũ. Review/Manage giữ guard project, feedback chưa lưu và mode versioned. Tên ngôn ngữ đo bằng đúng tên hiển thị; Theme/Layout/Vim vẫn đổi ngay, không chuyển thành draft Settings.

## Kết quả kiểm thử local (25/12/2026)

[Manifest bằng chứng, source/tree thực chạy, hash log/ảnh](M1B-OTHER-MENUS.manifest.json). Source test `92ff6f123c502d4893ac0ea323a6e9577ba859d7` trên candidate M1b-1 `e79afd34b4bb800792511866566b100a2a466ee4`, chưa phải main tích hợp. Lượt focused đầu trên `497ed04` thấy dư một newline khi chọn Styles bằng bàn phím. Lệnh chỉnh sửa đang focus trong menu nay sở hữu Enter/Space của chính nó trước khi trả focus về editor như toolbar thích ứng; không đổi thao tác chỉnh nguồn hay menu thường. Giữ test chỉnh đúng/Undo, thêm regression Math qua bàn phím.

| Kiểm tra | Kết quả thật |
|---|---|
| Ma trận sáu root EN/VI sáng/tối, compact/wide, Typst và không tab active | 32/32 ca, 192 inventory root, 602 menu con / 2.152 quan sát lệnh con (nhóm mới 346 / 1.448; File/Edit 256 / 704). Kiểm viewport/hit rect thật, chỗ nhãn/phím tắt/mũi tên, focus thật category/child/root, Left khi chuột đứng yên, Right mở lại, Escape, điều kiện bật/tắt, bất biến PDF/source/disk. Hai test Rust đạt, một raster ignored, 110,78 s. |
| Focused / viewport ngắn | 4/4 test focused (3,23 s): DOI mở/hủy EN/VI không gửi yêu cầu, chọn View Layout và khôi phục từ nút Layout trên cùng, Styles bằng chuột/bàn phím LaTeX/Typst đúng một edit + Undo, Math bàn phím cả hai định dạng, Styles khóa khi không project/không chrome native. Test 900×480 native Back nay chạy sáu root (5,54 s); kích hoạt an toàn File/Edit đạt (0,66 s). |
| Regression đường vào và guard cũ | Sáu test M1a/A2, palette pointer/AT/phím tắt, 12 ca PDF Find cùng guard target cũ và test quan sát R0 12 ca riêng, catalog/ID/JSON/chord, Ctrl-K/Overleaf, 4 test toolbar editor và ma trận geometry/cancel toolbar cũ (37,21 s) đạt. Test toolbar lịch sử vẫn ghi quan sát focus trước polish. |
| Static và snapshot | Fmt/i18n/diff, Clippy nghiêm ngặt mọi target toàn workspace và bộ snapshot thường 22/22 (8 so ảnh thật), yêu cầu renderer, không đổi golden. Inventory UI 474. |

Root mới: Insert 214 × 279 điểm logic, View 218–255 × 320, Format 214–229,312 × 260–292, Help 214 × 138. Cả chín hàng root View mới có vùng tương tác đầy đủ; View LaTeX lịch sử rộng 600 × 974 và 11/27 hàng bị cắt ở ca compact trong bộ ảnh đối chiếu. Menu con mới đo 214–276 điểm rộng, 74–324 điểm cao. Jump PDF to cursor vẫn khóa rõ khi PDF chưa xác minh.

## Rà ảnh và giới hạn

Renderer Vulkan phần mềm chụp 24/24 PNG đúng ID root cũ (8,39 s) và 44/44 ảnh menu con **chỉ hiện tại** (16,44 s). Kiểm hash toàn bộ 24 PNG/inventory lịch sử và source/PDF fixture; ảnh sau đúng kích thước. Đã xem toàn bộ cặp root và từng menu con, gồm View/Layout và điều hướng PDF compact nguyên cửa sổ: đủ chỗ chữ/phím tắt, giữ bo góc/khoảng cách pane, không thấy chồng nhãn/mũi tên hay menu con ngoài cửa sổ. Giữ nguyên manifest File/Edit và baseline R0. ID root đối chiếu ghép với `756a028` thời PR70, trước toolbar thích ứng PR71 và M1b-1; so độ gọn menu, **không quy mọi khác biệt pixel cả màn hình cho thay đổi R1 này**. Nhóm mới không có ảnh con cũ đối ứng.

Để chạy lại, chạy ma trận 32 ca và focused test với fixture riêng, sau đó chạy riêng `vux0b2b_root_menu_pictures` và `m1b_other_menu_group_pictures` yêu cầu Vulkan, mỗi lượt tạo thư mục `VUX0B_ROOT_MENU_PICTURES` riêng mới. Không gửi provider, mở picker native, cài hoặc compile thật. Rebase tích hợp, review độc lập đúng commit, full gate/CI và nghiệm thu bàn phím/AT/IME/window manager native vẫn riêng.
