# PHO Typeset — Roadmap UI/UX theo tham chiếu Overleaf

**English:** [OVERLEAF-UX-ROADMAP.en.md](OVERLEAF-UX-ROADMAP.en.md).
**Ngày:** 24/12/2026 · **Mốc:** main `79220b45ead88e756bd1d0503171b17aca9009dd` (PR22–46).
**Trạng thái hiện tại (25/12/2026, main `e30e678`, PR80):** baseline VUX-0a/0b editor, toolbar, PDF, sáu root và Dashboard theo phạm vi owner duyệt, style logo VUX-1, chỉnh nhỏ chrome/toolbar/PDF VUX-2 và menu M1a/M1b đã merge (PR62–80; [trạng thái và gate chính xác](ROADMAP-STATUS.vi.md)). Giữ màu tím/lavender logo, pane bo góc tách biệt, chỉ cải thiện nhỏ; thiết kế phẳng đã bác không giao. [Sửa CTA Dashboard lúc rỗng VUX-3a hẹp](VUX3A-DASHBOARD-CTA.vi.md) theo duyệt owner cũng merge PR80; không redesign Dashboard rộng hơn. Duyệt phạm vi VUX-4/5, M2/VUX-6 và nghiệm thu native còn mở; không suy ra quyền redesign rộng hay R2/R3.

**Tài liệu đi kèm:** [Roadmap thao tác và menu](OVERLEAF-FEATURE-ROADMAP.vi.md) đối chiếu sáu menu trong ảnh với lệnh local và các PR tính năng đề xuất. VUX-4 phụ trách trình bày; FP1 phụ trách đường vào lệnh.

[Chỉ mục trạng thái roadmap hiện tại](ROADMAP-STATUS.vi.md): giữ nguyên baseline ảnh/bằng chứng gốc bên dưới; trạng thái merge theo dõi riêng.

**Bằng chứng VUX-0a đã merge (PR62, main `de12f7d`):** xem [baseline workspace tổng hợp](VUX0A-BASELINE.vi.md) cho SHA test đúng, 32 PNG, 24 ca hình học compact và giới hạn. Tham chiếu/đo cũ bên dưới là lịch sử; các baseline VUX-0b theo phạm vi đã merge sau đó; state VUX-4/5 rộng hơn và nghiệm thu native còn mở. Đề xuất xanh lá/neutral cũ được thay bằng hướng tím/lavender theo logo mới nhất của owner; PR VUX-1 riêng phụ trách palette/style chi tiết, không phải VUX-0a.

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
| VUX-0 baseline và inventory | P0 R0 | **Bằng chứng R0 theo phạm vi đã merge:** [VUX-0a](VUX0A-BASELINE.vi.md) PR62 (24 compact /32 PNG), [0b1 editor](VUX0B-EDITOR.vi.md) PR64 (120/48), [0b2a toolbar editor](VUX0B-TOOLBAR.vi.md) PR68 (80 geometry/160 hủy/20 edit-Undo/32 PNG), [0b2b sáu root](VUX0B-ROOT-MENU.vi.md) PR72 (32/192 inventory/24 PNG), [0b3b quan sát Find](VUX0B3B-PDF-FIND.vi.md) PR69 (12), [0b3 toolbar PDF](VUX0B3-PDF-TOOLBAR.vi.md) PR77 (28/36), [0b4 Dashboard](VUX0B-DASHBOARD.vi.md) PR79 (28 geometry/8 chuột/4 dirty Resume/32 PNG). Giữ nguyên manifest gốc và giới hạn đúng source test. State Search/Review/History/settings/log rộng hơn và QA native riêng; không khẳng định native/performance. |
| VUX-1 palette + button | P1 R1 | **Merge PR63** (`2e51427`); pin ngữ nghĩa tím/lavender/neutral logo riêng Typeset, primary/split/outline/ghost/toggle/segmented, contrast/focus/disabled. [Bằng chứng thật](VUX1-STYLE-EVIDENCE.vi.md): 9 focused, 24+32 đối chiếu, tám phép so ảnh thường; owner đã review palette. Không đổi dependency chung/logo. |
| VUX-2 editor chrome, density | P1 R1 | **R1 theo phạm vi đã merge:** [2a](VUX2A-REFINED.vi.md) PR66 giữ pane bo góc tách biệt, rail/palette, chỉ nối hai nét rule (48 cặp, không đổi golden); toolbar thích ứng [2b1](VUX2B1-TOOLBAR.vi.md) PR71, [Heading/More 2b2](VUX2B2-POPUPS.vi.md) PR73, compact PDF Find 2c1 PR70, [PDF Zoom 2c2](VUX2C2-PDF-ZOOM.vi.md) PR78 (28/28 trả focus Escape, 36 cặp ảnh). Giữ Code/Visual, split/focus/titlebar, dirty close, bàn phím/source. Insert rộng thêm/breadcrumb tùy chọn, I/O chậm/performance/native QA riêng; không đổi semantics stale Export. |
| VUX-3 dashboard | P1 R1 | [Baseline PR79](VUX0B-DASHBOARD.vi.md) đã merge. **Sửa nhãn/layout CTA lúc rỗng [VUX-3a](VUX3A-DASHBOARD-CTA.vi.md) hẹp đã duyệt merge PR80** (`e30e678`): 24 shell/2 component hẹp, 32 PNG đối chiếu, 22 test snapshot thường, không đổi golden; giữ control cũ, geometry có dữ liệu và guard. Giữ table/header/nav/tag/card lúc có dữ liệu, semantics registry. Redesign rộng hay mutation metadata phải tách phạm vi; không suy từ CTA rỗng đã đo. |
| VUX-4 Search, Review, History + menu | P1 R1 visual, R2 nếu đổi hành vi | **Còn mở, duyệt phạm vi riêng.** Panel hierarchy, line/tab/timeline/diff, separator/selection shortcut, scroll/overflow. Gom menu root M1b đã merge PR75/76; không làm style trùng. Chụp state synthetic có guard hiện tại, giữ stale generation, Accept/Reject/Undo/Restore, không đổi format portable. |
| VUX-5 Settings, PDF/Logs | P1 R1 visual, R2 nếu đổi hành vi | **Còn mở, duyệt phạm vi riêng.** Nhóm field/tab/toggle/scroll/footer, log và toolbar PDF/count/back/affordance; compact Find/Zoom đã sửa trong VUX-2. Giữ F07 trust build, warning, Stop/freshness, receipt-first/no-clobber export, guard canceled-stale. |
| VUX-6 QA và evidence | P0/P1 R0 | **Còn mở.** Render đối chiếu ma trận synthetic rộng hơn, kiểm đường vào M2, gate đúng source và native QA W01–08, QA-01/02/03 gồm trợ năng/IME/window manager. Đối chiếu cùng state/content/capture area; không nói 1:1/native từ headless. Package và performance thật tách riêng. |

**Phần toolbar editor thích ứng VUX-2b1 (ghi nhận triển khai R1 lịch sử, nay PR71):** thay ngưỡng rộng đo sau
Undo/Redo bằng ngân sách điểm logic xác định từ đo icon, mặt menu Heading và switch Code|Visual
đã dịch hiện có. Dành Undo/Redo, More, Code|Visual và Find trước; đưa nguyên nhóm Heading,
Bold+Italic, Settings rồi cặp list lên toolbar khi đủ kích thước đo. Heading/emphasis chưa đủ
chỗ và cặp list bị chuyển vẫn ở More đúng một lần. Heading overflow là danh sách cấp phẳng hiện
có, không popup lồng; giữ các tác vụ chèn khác và gate LaTeX/Typst. Settings compact vẫn tới từ
Edit → Settings ở source đó; đường M1b đã merge là Edit → Preferences → Settings. Trường hợp cực hẹp không đủ core dùng hai hàng toolbar; không đổi min/gap pane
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
**VUX-2b1 đã merge qua PR71** sau review độc lập, gate local 966 test qua (15 bỏ qua) và CI test/package-linux xanh. **VUX-2b2: Heading/More của editor** đo hàng theo nội dung, chỉ trả focus về nút mở còn hiệu lực khi nhấn Escape. [Kết quả đối chiếu và giới hạn](VUX2B2-POPUPS.vi.md): 11 biến thể popup, 160/160 lần Escape trả focus, 20 ca sửa/Undo và 32 cặp ảnh; không đổi golden hay dạng pane. VUX-2b2 sau đó merge PR73 (969/0/16). Sửa compact Zoom PDF sau đó merge PR78, nhóm menu root merge PR75/76; Dashboard R0 merge PR79 và sửa CTA hẹp merge PR80. Đưa thêm nhóm chèn lên toolbar và kiểm tra toolbar/breadcrumb rộng hơn vẫn tách phạm vi.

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
