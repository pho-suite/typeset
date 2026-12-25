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

## Kế hoạch kiểm thử (chưa thực thi)

- Mở rộng ma trận thật 28 ca LaTeX + 4 Typst/không tab active, ca hẹp 900×480 và một ca tổng hợp không project/không chrome native. Đếm đủ từng lệnh, đúng điều kiện bật/tắt, đảm bảo chỗ nhãn/phím tắt/mũi tên, hit rect thực, vùng submenu và focus Left/Right/Escape khi con trỏ đứng yên; kiểm cả focus owner thực và AccessKit.
- Giữ test palette pointer/AT, File/Edit, PDF Find và mở/hủy cũ. Thử mở/hủy DOI (không gửi yêu cầu), chọn Layout trong View rồi khôi phục từ nút Layout trên cùng, Styles bằng pointer/bàn phím với hai ngôn ngữ/định dạng và một lần Undo, lệnh Styles bị khóa khi không có project. Kiểm byte nguồn, định danh PDF, trust/quyền và dialog. Không chạy provider, picker native, cài đặt hay compiler.
- Chụp lại 24 root trên base/candidate tích hợp đúng và 44 ảnh submenu (bốn tổ hợp ngôn ngữ/theme/kích thước × 11 category) trong thư mục riêng mới. Không tạo lại golden hay thay minh chứng VUX-0b2b lịch sử. Gate bảo mật toàn bộ, review độc lập và hai CI đúng commit trước merge.

Đây là kế hoạch chưa có kết quả kiểm thử, không thay nghiệm thu bàn phím/AT/IME/window manager native.
