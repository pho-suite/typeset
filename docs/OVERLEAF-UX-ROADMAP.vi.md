# PHO Typeset — Roadmap UI/UX theo tham chiếu Overleaf

**English:** [OVERLEAF-UX-ROADMAP.en.md](OVERLEAF-UX-ROADMAP.en.md).
**Ngày:** 24/12/2026 · **Mốc:** main `79220b45ead88e756bd1d0503171b17aca9009dd` (PR22–46).
**Trạng thái:** kế hoạch giao diện; [palette/style logo VUX-1](VUX1-STYLE-EVIDENCE.vi.md) merge PR63, [bằng chứng editor VUX-0b1](VUX0B-EDITOR.vi.md) merge PR64. Owner chốt lại 24/12 21:47–21:48: chỉ cải thiện nhỏ, giữ pane bo góc và tách biệt. [VUX-2a cải thiện nhỏ điều chỉnh](VUX2A-REFINED.vi.md) đã merge PR66 (`af024ab`; 48/48 ảnh đối chiếu, không update golden); [baseline toolbar VUX-0b2a](VUX0B-TOOLBAR.vi.md) đã merge PR68 (`d654d63`); [quan sát PDF Find VUX-0b3b](VUX0B3B-PDF-FIND.vi.md) merge PR69 (`cae9c2e`), 12/12 ca field clip (không nghiệm thu geometry); [baseline toolbar PDF VUX-0b3](VUX0B3-PDF-TOOLBAR.vi.md) local 28/28 control thật và 36/36 PNG tổng hợp trên source test PR67 đã ghi, còn chờ full gate/merge. PR70 (`b54085b`) đã sửa Find compact; [toolbar editor thích ứng](VUX2B1-TOOLBAR.vi.md) đã merge PR71 (`ed282eb`; 966 pass, 15 ignored). [Baseline sáu menu gốc](VUX0B-ROOT-MENU.vi.md) đã merge PR72 (`796d441`); [popup Heading/More](VUX2B2-POPUPS.vi.md) merge PR73 (`3da2b6e`); sửa mở palette PR74 (`d1ede6f`) và [gom File/Edit](M1B-FILE-EDIT.vi.md) PR75 (`f78151e`) đã merge. Độ rộng/focus popup Zoom, gom menu còn lại và nghiệm thu native tách riêng.

**Tài liệu đi kèm:** [Roadmap thao tác và menu](OVERLEAF-FEATURE-ROADMAP.vi.md) đối chiếu sáu menu trong ảnh với lệnh local và các PR tính năng đề xuất. VUX-4 phụ trách trình bày; FP1 phụ trách đường vào lệnh.

[Chỉ mục trạng thái roadmap hiện tại](ROADMAP-STATUS.vi.md): giữ nguyên baseline ảnh/bằng chứng gốc bên dưới; trạng thái merge theo dõi riêng.

**Bằng chứng VUX-0a đã merge (PR62, main `de12f7d`):** xem [baseline workspace tổng hợp](VUX0A-BASELINE.vi.md) cho SHA test đúng, 32 PNG, 24 ca hình học compact và giới hạn. Tham chiếu/đo cũ bên dưới là lịch sử; ma trận trạng thái còn lại VUX-0b và nghiệm thu native vẫn mở. Đề xuất xanh lá/neutral cũ được thay bằng hướng tím/lavender theo logo mới nhất của owner; PR VUX-1 riêng phụ trách palette/style chi tiết, không phải VUX-0a.

## 1. Mục tiêu và bằng chứng

Mục tiêu của người dùng: làm workspace viết tài liệu gần trải nghiệm Overleaf nhất trong khả
năng thực tế, gồm hệ phân cấp button, tỷ lệ, độ dày menu, hover/focus/selection
và tương tác. Giữ tên, logo, icon được cấp phép của PHO, workflow local-first, lifecycle cửa sổ
desktop và accessibility EN/VI. Mục tiêu visual này mở rộng mục tiêu học bố cục cũ, không cho phép
copy mã/asset/branding hay nới bảo mật.
**Owner chốt lại (24/12, 19:54):** style tương đương Overleaf, màu phù hợp logo Typeset hiện
tại. Màu xanh Overleaf quan sát bên dưới chỉ là bằng chứng tham chiếu lịch sử, không phải
palette sản phẩm. Thay hướng xanh lá dự kiến cũ bằng màu tím/lavender từ logo PHO Typeset
hiện có, không sửa logo để giống tham chiếu.

Đã xem 33 ảnh tham chiếu local trong `ChatGPTReview/overleaf-ui-2026-12-22/` (22/12/2026,
1920×1080, chủ yếu theme sáng), PLAN/CLASSIFICATION đi kèm, bộ ảnh Typeset
`ChatGPTReview/workspace-egui-2026-12-24/` (900/1366/1920) và bằng chứng render headless
WORKSPACE-QA ngày 24/12 (900×600, 1024×768, 1366×768, 1920×1080, light/dark). Các ảnh
Typeset có trước một số thay đổi merge. Đã chụp lại ngày 24/12 lúc 14:39, dùng UI main
79220b4 cộng candidate ProjectStore chỉ sửa khóa (không đổi UI), bằng test ignored
`workspace_pictures` hiện có. Đã inspect 8 PNG render thật ở bốn viewport nêu trên, hai
theme; test 1/1 pass, fixture PDF nhận dạng Unverified, source không đổi, build untrusted,
autosave tắt. Đây là workspace hiện tại ở headless, không phải ảnh desktop native: viewport
giả lập không xác nhận caption OS hay hành vi window manager. P0 còn cần các trạng thái
tổng hợp tương đương khác và chụp lại candidate mới trước đổi style. Tuyệt đối không commit/đưa ảnh Overleaf, tên dự án/tài khoản,
nội dung tài liệu, URL hay screenshot cá nhân vào repo. So sánh UI bằng fixture tổng hợp,
loại browser chrome/OS frame và pixel riêng nội dung tài liệu.

PLAN ngày 22/12 trước chủ yếu xử lý chức năng còn thiếu; PR22–46 đã làm workspace thu gọn,
search, Code/Visual semantic, Review, History, dashboard, References local, Feedback, PDF giữ
trang khi resize và title bar tích hợp. Không viết lại các luồng này hay coi nút cloud là gap.
Đây là đợt visual/interaction riêng.

### Màu quan sát (lấy mẫu vùng đồng nhất trong ảnh, không dùng CSS Overleaf)

| Vai trò | Overleaf light | PHO light (workspace 1366 mới) | Đích |
|---|---|---|---|
| Compile / New project / mode chọn | `#098842` | `#1B77D7` | pill tím thương hiệu, chữ trắng theme sáng |
| Page/editor/menu | `#FFFFFF` | `#FFFFFF` | nền trắng sạch |
| Canvas PDF/workspace | `#F4F5F6` | PDF `#D6D6D6`, frame `#F0F0F0` | neutral sáng hơn, trang nổi rõ |
| Hàng tree/nav chọn | `#EAF6EF`, chữ gần `#195936` | `#CCCCCC`, icon xanh dương | mảng màu thương hiệu nhạt và marker chọn độc lập |
| Track mode/đường phân cách | `#E7E9EE` | xám | viền/toggle neutral lạnh |
| Chữ chính | gần `#1B222C` | editor `#2A2C30` | neutral dễ đọc, không làm mờ chữ active |

Các giá trị trên là số đo tham chiếu, không phải specification sao chép. Asset logo thật
`assets/brand/pho-typeset.svg` mà `icons.rs::APP_ICON_SVG` sử dụng, thay lần cuối tại #21
(`fb75596`), là nguồn màu thương hiệu: bát, bút, đũa `#6D28D9`; hơi và highlight
`#C4B5FD`. VUX-1 dùng tím và lavender đúng logo cho hai theme, shade tương tác riêng đủ
contrast và neutral tint nhẹ. Không có ảnh Overleaf dark đối chiếu tương đương. Candidate:

| Vai trò | Sáng | Tối |
|---|---|---|
| Primary / hover / pressed; chữ | `#6D28D9` / `#5B21B6` / `#4C1D95`; trắng | `#C4B5FD` / `#D3C6FE` / `#AD99F0`; `#251548` |
| Frame / surface / PDF canvas / raised | `#F2F1F6` / trắng / `#F4F3F8` / trắng | `#201A2C` / `#2A2438` / `#2A2438` / `#342C44` |
| Chữ chính / phụ | `#252038` / `#59536C` | `#F0ECF8` / `#D2CADF` |
| Selected / marker độc lập | `#E9E0FB` / `#5B21B6` | `#4A3A63` / `#D5C5FF` |
| Outline / separator / focus neutral | `#7A718A` / `#DCD8E7` / `#49316F` | `#BAAACF` / `#51445F` / `#D6C6FF` |
| Hover / pressed neutral | `#EEEAF5` / `#E3D9F5` | `#3A2F4C` / `#514069` |
| Nền chọn text source (riêng, không phải accent đặc) | `#F6F0FF` | `#3B2356` |

Contrast sRGB tính tĩnh cho chữ primary/hover/pressed lần lượt 7,10/8,98/10,95:1 sáng,
8,89/10,38/6,71:1 tối; marker selected 7,07:1 sáng và 6,39:1 tối. Đây là phép tính
cặp màu candidate, không phải pass trạng thái render hay QA native. Kiểm màu resolve/
composite thật, gồm focus trên fill primary, chữ bật ≥4,5:1, control/focus/active ≥3:1,
separator ≥1,15 trên frame/surface và test tách layer hiện có. Nền chọn source riêng nhạt
và opaque tránh tint cộng dồn trên active line, giữ màu glyph syntax Code hiện có cùng marker
vùng chọn 1 pt/caret có contrast. Block Visual gập được chọn chỉ vẽ viền thay vì che chữ/ảnh;
TextEdit cổ điển giữ quy tắc màu chữ được chọn hiện có. Nền hover nhạt của menu không là
marker focus bàn phím: mục bật có focus vẽ ring 2 pt rõ. Giữ màu giấy PDF, vùng chọn PDF,
syntax, success/warning/error và diff ngữ nghĩa; không đổi màu ý nghĩa để theo thương hiệu.
Không đổi shared theme hay schema preference.

## 2. Ma trận gap và hướng thiết kế

| Nhóm ảnh | Hiện trạng (main/ảnh baseline) | Đích visual/tương tác, không viết lại chức năng |
|---|---|---|
| 01–06 Dashboard | All/Workspace/Favorites/Templates/Archive/Trash, tag/search local, style suite | Nav gần trắng, canvas xám sáng, hàng gọn, tag chọn tint thương hiệu, count, search icon, pill New project; metadata local, không Owner cloud/Account/Upgrade/Shared |
| 07 Editor | rail/tree/outline/editor/PDF resize, Code/Visual, title bar mới; compile xanh dương, vùng chọn xám | Tham chiếu panel phẳng, nhưng theo chốt mới nhất giữ pane Typeset bo góc/tách biệt và gap 4pt hiện có; đường kẻ mảnh, header/tab/toolbar/PDF căn hàng, nút mode tím thương hiệu, icon nhẹ và nguồn dày vừa đủ; toolbar rộng 1920 vẫn còn nhiều thao tác trong More |
| 08 Search | case/word/keyboard và nhóm kết quả đã có | Input + Search gọn, marker toggle, kết quả/empty state có padding, kết quả active rõ |
| 09–13 Sidebar | Git/References/Review/AI/help local; Review và quyết định có guard | rail icon và selected đồng bộ, tiêu đề/close rõ, tab Current file/Overview ở nơi có luồng thật; không làm chat collaborator hay integration giả |
| 14–19 Settings | Editor/Compiler/Appearance/References... local | layout tab trái, field phải, mô tả secondary, toggle màu thương hiệu, control border rõ, footer scroll; không subscription/account/notification cloud |
| 20–26 Menu | command catalog, editor/insert/format | Icon/text không fill lúc idle, hover/check/disabled, nhóm separator, shortcut phải, popup cuộn và menu con tốt; không thêm hành vi phá huỷ |
| 27 History | timeline/labels/compare/restore an toàn local đã merge (#27–28); Back trên hàng caption và gutter #51 đã merge | view lịch sử riêng, list file trái, diff read-only giữa, timeline/label phải, restore wording an toàn; không premium gate |
| 28 Layout | split/editor-only/PDF-only/focus, title bar tích hợp | popover check + icon/label/shortcut, caption sau Layout ở nền tảng hỗ trợ; giữ native fallback |
| 29–32 Compile/Logs/PDF | compile/Stop có trust, PDF last-good, logs, zoom/download, worker F07 có guard (#52) và F01 bằng chứng nguồn fail-closed (#59) đã merge | split button màu thương hiệu và dropdown riêng, toolbar gọn, tab/count/diagnostic/back PDF, page/zoom bên phải, menu cuộn khi hẹp; không che stale/trust/error |
| 33 AI | opt-in hiện có | chỉ chỉnh style của control thật, không TeXGPT brand, model/service mới hay auto-send |

## 3. Chuẩn component và geometry

- Đo phần nội dung app, không browser chrome. Ảnh 1920 cho rail khoảng 40px, sidebar file khoảng
  280px, code/PDF chia phần còn lại (~40%/40% bề rộng nội dung). Các số là mục tiêu logical
  point, không phải pixel thiết bị: rail 40–44pt, sidebar 240–280pt ở cửa sổ rộng, tab/toolbar
  32–36pt, header chính 36–40pt, row file/menu 28–32pt, nhịp 4/8/12pt. Hit/focus target vẫn
  ≥28–32pt, Accessibility name không mất vì ellipsis; không thu nhỏ quá để giống ảnh.
- Primary pill/split (Compile, New project, xác nhận an toàn phù hợp): cao visual 28–32pt,
  bo khoảng nửa chiều cao, chữ rõ, divider và vùng focus riêng cho nút chính/chevron. Màu
  Stop/error/destructive vẫn semantic. Secondary outline/neutral bo 4–6pt, viền nhẹ; icon
  toolbar phẳng lúc idle, hover nhạt và focus/active rõ. Code/Visual chung một segmented track,
  pill màu thương hiệu cho mode chọn; không có mode thứ ba. Input/dialog button độ cao nhất quán,
  popup separator phẳng và shadow vừa phải, không thêm viền đôi.
- Căn pane header/tab/PDF toolbar; theo chốt 21:47–21:48 giữ pane bo góc/tách biệt và gap 4pt
  đã chốt trong §10.3, giữ fill/geometry cũ; chỉ cải thiện nhỏ, không làm pane vuông/phẳng. Ảnh 1920 mới vẫn chủ yếu Undo/Redo/Heading/B/I/More,
ảnh 900/1024 chủ đích overflow. VUX-2 cần hiển thị thêm lệnh có sẵn khi pane rộng theo kích
thước thật, không viết lại command. Splitter mảnh có vùng kéo/resize lớn disjoint, tên
  trợ năng và semantics double-click/focus. Ở 900/1024 đưa thao tác phụ vào overflow có tên,
  Layout, Compile/Stop, Code/Visual, Close, page/zoom chính luôn truy cập. Giữ caption
  drag/resize/dirty Close và fallback native; không giả browser header/copy brand.
- Một định nghĩa theme **riêng Typeset** trong `theme.rs` bằng pins/`RootEnv` của craft-theme
  hiện có và semantic `Tokens`, để cả craft-ui lẫn `widgets.rs` lấy cùng palette. Không đổi
  dependency/revision/theme mặc định các app PHO khác. Giữ preference System/Light/Dark.
  Nếu cần tùy chọn lưu lại suite/classic style, tách settings R2 riêng, không tạo state thứ hai
  trong đợt visual. Không thay logo/asset chung của PHO.
- File dự kiến: `theme.rs`, `components.rs`, `widgets.rs`, `icons.rs`, `shell.rs`,
  `window_chrome.rs`, `editor.rs`, `dashboard.rs`, `dialogs.rs`/`app_dialogs.rs`,
  `review_panel.rs`, `review_runtime.rs`, `history_view.rs`, `pdf_pane.rs`, `pdf.rs`,
  i18n và test/snapshot. Tách style khỏi F07 worker, F05 metadata và sửa khóa;
  không viết lại safety logic/backend để giống ảnh.

## 4. Roadmap triển khai (PR nhỏ, review riêng)

| Phase | Ưu tiên/rủi ro | Phạm vi và điều kiện xong |
|---|---|---|
| VUX-0 baseline và inventory | P0 R0 | [VUX-0a](VUX0A-BASELINE.vi.md) đã merge PR62 với 32 ca raster Code (LineEditor mặc định production)/split thật và 24 ca AccessKit compact (EN/VI, hai theme, compact 100/125/150%) ở candidate test đúng đã ghi. [Bằng chứng VUX-0b1 editor](VUX0B-EDITOR.vi.md) đã merge PR64 (`a1a5123`, full gate 950 pass/0 fail/14 ignored), 48 PNG tương đương và 120 ca compact trên năm trạng thái thật, có giới hạn. [Bằng chứng toolbar VUX-0b2a](VUX0B-TOOLBAR.vi.md) đã merge PR68 (`d654d63`): ảnh trước ghi 80 geometry/160 lần hủy popup, 20 edit/Undo, 32 PNG đối chiếu và regression 120 compact cũ; manifest lịch sử không đổi. [Baseline PDF Find VUX-0b3b](VUX0B3B-PDF-FIND.vi.md) merge PR69 (`cae9c2e`), 12 ca compact thấy field/Close clip; sửa geometry Find compact riêng đã merge PR70 (`b54085b`). [VUX-0b3 toolbar PDF](VUX0B3-PDF-TOOLBAR.vi.md) ghi nhận 28/28 ca control và 36/36 PNG trên source test dựa PR67; quan sát hình học/focus lịch sử không chứng nhận sửa popup Zoom. Baseline sáu menu gốc VUX-0b2b đã merge PR72, giữ minh chứng lịch sử riêng. Dashboard và các trạng thái đối chiếu còn lại vẫn mở. Chỉ chụp native khi owner cho phép; không chụp cả desktop. Chỉ test/bằng chứng; không đổi runtime/style. |
| VUX-1 palette + button | P1 R1 | Pins tím/lavender/neutral theo logo riêng Typeset, primary/split/outline/ghost/toggle/segmented, contrast/focus/disabled/pressed. Local [9 test focused, 24+32 ca đối chiếu và tám phép so golden](VUX1-STYLE-EVIDENCE.vi.md) đã kiểm; owner đã xem palette. Đã merge PR63 (`2e51427`); VUX-0b/phase sau tách riêng. |
| VUX-2 editor chrome, density | P1 R1 | [VUX-2a cải thiện nhỏ điều chỉnh](VUX2A-REFINED.vi.md): giữ pane bo góc/tách biệt, rail, width, style tab và palette cũ; chỉ nối nét rule sidebar sẵn qua padding. 32+2+24+120 ca thật, 4 test M1a và 48 PNG đối chiếu pass; geometry/state chọn không đổi, 22 test snapshot thường pass không tạo lại golden; đã merge PR66 (`af024ab`), nghiệm thu native riêng. Candidate phẳng/vuông trước không giao; không dùng golden cũ của candidate đó. Toolbar editor thích ứng VUX-2b1 đã merge PR71; popup Heading/More VUX-2b2 đã merge PR73; ứng viên VUX-2c chiều rộng popup PDF/focus trở lại đo trong VUX-0b3, lỗi tiếp cận Find riêng ghi ở PR69 (R0 không đổi hành vi). Giữ Code/Visual, split/focus/titlebar, dirty Close, bàn phím và source semantics. |
| VUX-3 dashboard | P1 R1 | Style nav/search/table/tag/empty/count/footer, responsive; giữ metadata semantics và Favorites/Templates/Archive/Trash. Test active project/metadata guard, hidden filter/bàn phím; mutation metadata mới phải R2 riêng. |
| VUX-4 Search, Review, History + menu | P1 R1 visual, R2 nếu đổi hành vi | Panel hierarchy, line/tab/timeline/diff, menu separator/check/shortcut và cuộn/overflow. Test generation stale, Accept/Reject/Undo/Restore guard, không đổi format portable. |
| VUX-5 Settings, PDF/Logs | P1 R1 visual, R2 nếu đổi hành vi | Field/tab/toggle nhóm, footer/scroll, popover đồng bộ, log và toolbar, page/zoom/download. Sau F07 worker ổn định; giữ trust/warning/Stop/freshness/receipt-first/no-clobber. |
| VUX-6 QA và evidence | P0/P1 R0 | Render trước/sau fixture cùng trạng thái, hai theme và tỷ lệ; inspect toàn bộ, full gate, native QA W01–08 incl trợ năng/IME/window manager. Không tuyên bố 1:1/native pass từ headless. |

**Phần toolbar editor thích ứng VUX-2b1 (R1, ứng viên triển khai):** thay ngưỡng rộng đo sau
Undo/Redo bằng ngân sách điểm logic xác định từ đo icon, mặt menu Heading và switch Code|Visual
đã dịch hiện có. Dành Undo/Redo, More, Code|Visual và Find trước; đưa nguyên nhóm Heading,
Bold+Italic, Settings rồi cặp list lên toolbar khi đủ kích thước đo. Heading/emphasis chưa đủ
chỗ và cặp list bị chuyển vẫn ở More đúng một lần. Heading overflow là danh sách cấp phẳng hiện
có, không popup lồng; giữ các tác vụ chèn khác và gate LaTeX/Typst. Settings compact vẫn tới từ
Edit → Settings. Trường hợp cực hẹp không đủ core dùng hai hàng toolbar; không đổi min/gap pane
hay semantics. Khi đổi phân hoạch, project/file active hoặc Escape chỉ đóng popup toolbar đang mở.
ID từng dòng theo tác vụ, phân hoạch và project/file active, không theo vị trí menu tái sử dụng;
dải icon chèn tự xuống hàng trong chiều rộng menu hiện có. Một intent hoãn dùng handler cũ,
không thêm command ID, đường ghi nguồn/build hay persistence. Test xác định bao quát
biên rộng, chuột/AccessKit/bàn phím trên đường trực tiếp/overflow, ID cũ sau resize/chuyển tab
và mở lại, hit chuột compact 900 điểm EN/VI tại 100/125/150%, hủy, vùng chọn Unicode và một Undo
qua Code/Visual hiện có, đĩa giữ nguyên, không gọi compiler. QA VUX-0b2a đối chiếu nay kiểm partition nhóm trực tiếp thật và bù chính xác trong More, ID lệnh không trùng, geometry wrap/clip hit thật; giữ 80 geometry/160 lần hủy popup và 20 edit/Undo (4 click con trỏ Numbered list trực tiếp hoặc overflow theo nhóm thật), cùng 32 ID ảnh. Geometry VUX-0a/b1 giữ thứ tự cùng hàng hoặc hàng dọc tách thật không chồng. Manifest ảnh trước giữ nguyên. [Kết quả focused thật và evidence đối chiếu sau](VUX2B1-TOOLBAR.vi.md): 4 test thường,
80/160/20 ca (gồm 4 click con trỏ thật), 32 PNG, 24+120 ca trước và Clippy nghiêm ngặt
pass trên candidate đã ghi trước rebase PR69. Bốn diff golden thường có chủ đích đã review và
copy riêng từng file. Candidate đúng sau rebase PR69 pass 22/22 snapshot thường,
4 candidate + 80/160/20 + 24/120 và Clippy nghiêm ngặt. Vẫn cần full gate/CI/review
độc lập đúng rebase PR70 trước merge; không khẳng định IME/window-manager/AT native hay hiệu năng.
**VUX-2b1 đã merge qua PR71** sau review độc lập, gate local 966 test qua (15 bỏ qua) và CI test/package-linux xanh. **VUX-2b2: Heading/More của editor** đo hàng theo nội dung, chỉ trả focus về nút mở còn hiệu lực khi nhấn Escape. [Kết quả đối chiếu và giới hạn](VUX2B2-POPUPS.vi.md): 11 biến thể popup, 160/160 lần Escape trả focus, 20 ca sửa/Undo và 32 cặp ảnh; không đổi golden hay dạng pane. VUX-2b2 vẫn cần gate tích hợp, review độc lập và CI. Đưa thêm nhóm chèn lên toolbar, kiểm tra toolbar/breadcrumb rộng hơn, Dashboard, PDF và menu chính vẫn là các mục riêng.

Người dùng yêu cầu roadmap, không mặc nhiên duyệt feature R2/R3 mới. Backend/dependency/
shared-theme rev, PDF cửa sổ phụ, account/network, AI auto-send, đổi semantics ghi source hay
field settings/registry mới phải scope và xin duyệt riêng. P3 tùy chọn giữ trong UI-PLAN.

## 5. Nghiệm thu và rubric review

- Mỗi PR: reviewer độc lập, full gate nguyên vẹn (`REQUIRE_SNAPSHOTS=1
  ./scripts/security-check.sh`), hai CI xanh, không còn finding P1/P2; chỉ cập nhật snapshot
  thay đổi có chủ đích và inspect. Không raw color/spacing ngoài kit, không control giả/
  copy screenshot asset, app local tiếp tục chạy.
- Trạng thái cần đối chiếu: dashboard full/empty/tag/search; editor split/editor-only/PDF-only,
  Code/Visual, overflow nhỏ; search có/trống, Review không/có comment và dirty guard, history
  snapshot/diff; Settings Editor/Compiler/Appearance/References; menu Layout/Recompile/PDF
  zoom và popup; log/error/warning/compiler running/Stop, PDF Outdated/Unverified. Chỉ fixture
  tổng hợp, không caption/tài liệu/người dùng thật.
- Đo được: test contrast hiện hữu ≥4,5:1 chữ chính/phụ/enabled và chữ trên primary, ≥3:1
  border control/focus/active icon; test layer separation/syntax/diff dễ đọc. Header căn hàng
  sai lệch không giải thích ≤2pt; không clipping button/menu/header ở 900×600 và 1024×768
  logical, EN/VI 100/125/150%. AccessKit bounds dương, bàn phím Tab/Enter/Space/Esc,
  disabled/shortcut hiện hữu, Space không chèn source ngoài ý muốn; mở rộng test hover/focus/pressed/
  selected/disabled (contrast test hiện tại chưa đo đủ mọi state); tooltip/name cho icon.
- Giữ budget hiệu năng: không I/O mỗi frame/mạng khi đổi style; đo idle CPU, typing latency,
  resize/render PDF peak memory với fixture và kết quả F03/F07, ghi p50/p95, máy/scale và
  regression thật nếu có.
- Native Linux/X11/Wayland, Windows/macOS package: kéo/resize/thu/phóng/khôi phục/đóng,
  snap, monitor DPI, IME, Orca/NVDA/VoiceOver, clean install/recover phải nghiệm thu thật
  trước release. Ảnh headless chỉ evidence, owner có thể duyệt thẩm mỹ riêng.

**Thứ tự khuyến nghị:** VUX-0/1/2 trước để giải quyết ngay màu/button/chrome, giữ an toàn các
chức năng đã có. Chỉ cập nhật bảng design system thực thi sau khi mỗi PR visual merge.
F03 chỉ đo (#53), F05 Remove (#50), F04 Trash project mở (#55), worker F07 (#52) và lock
ProjectStore (#47) đã merge riêng; QA nền tảng/native và đo I/O chậm/luồng UI thật vẫn là việc
riêng còn mở. Không trộn redesign vào R2.
