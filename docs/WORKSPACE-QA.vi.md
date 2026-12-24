# Bằng chứng nghiệm thu workspace (W01–W08)

Trạng thái: **QA headless một phần, chưa nghiệm thu native**, 2026-12-24. Đợt R0 test/tài
liệu này kiểm workspace soạn thảo thu gọn trên base `b5545fa` cùng harness test mới.
Xem [UI-PLAN.vi.md §10.3](UI-PLAN.vi.md#103-không-gian-soạn-thảo-có-thể-thu-gọn-2026-12-24-r1).
English: [WORKSPACE-QA.en.md](WORKSPACE-QA.en.md).

## Lần chạy đã ghi nhận

- Linux headless, workspace library offline/locked, profile test phát triển, một job Cargo.
  35 test chọn lọc đạt (32 UI, 2 build, 1 engine), 0 lỗi. Test ignored `workspace_pictures`
  được chạy riêng cũng đạt (1 test, tám PNG). Đây không phải full gate phát hành.
- Hai test mới/mở rộng dùng bản sao tạm của mẫu tổng hợp trong repo
  `sample/hello/{main.tex,pho-typeset.toml,sections/method.tex}`, không dùng mẫu người dùng đã sửa,
  project đang mở hay ảnh màn hình desktop thật. Test render cần `sample/hello/main.pdf`
  đã có, khớp mẫu và ignored (lần này một trang, 612×792 pt); cả hai tắt autosave,
  kiểm chưa cấp quyền build, tài liệu không dirty và byte nguồn main không đổi. Test mới không gọi
  compiler. Hồi quy build hiện có dùng executable giả không sinh output; test cài compiler dừng
  ở UI xem lại/xác nhận, không tải về.
- Test không ignored mới `workspace_synthetic_dpi_keeps_localized_editor_and_compile_controls_reachable`
  chạy giao diện EN/VI ở 1,25/1,50 pixel mỗi point tổng hợp, viewport 1024×768
  **point logic**. Kiểm hệ số scale, bounds AccessKit của Code, Visual, Compile và tab main.tex
  nằm trong viewport, hai điều khiển chế độ không chồng nhau. Đây không phải test scale OS native,
  cũng không chứng minh đọc bằng giọng nói, duyệt focus toàn bộ menu hay IME.

## Kiểm tra ảnh render

Đã mở và kiểm bằng mắt cả tám PNG ở 1 pixel mỗi point, tiếng Anh, layout chia ba, Light và Dark.
Trang PDF, tiêu đề và nội dung thực sự được render, không chỉ ô loading rỗng. Cảnh báo PDF
tìm thấy trên đĩa/chưa xác minh luôn hiện ở hai giao diện.

| Viewport (pixel) | Quan sát Light + Dark |
|---|---|
| 900×600 | Sidebar, editor, PDF tách riêng; More thu gọn và zoom PDF hiện, không che Code/Visual và Recompile. Cảnh báo xuống hai dòng; PDF vừa ở 45%, nhỏ nhưng nằm trong panel. Nguồn dưới dòng 20 cần cuộn bình thường. |
| 1024×768 | Editor thu gọn tương tự, cây tệp và outline hiện; thanh status nguyên vẹn, dòng nguồn dài xuống dòng trong editor; PDF 50%, cảnh báo xuống dòng. |
| 1366×768 | Card editor/PDF riêng, thấy hết nguồn đến cuối tài liệu, PDF 78%, nút trang và zoom hiện, cảnh báo chưa xác minh vừa một dòng. |
| 1920×1080 | Hiện điều khiển tiêu đề/đậm/nghiêng và chú thích/trang PDF; đủ độ rộng nguồn/PDF, thấy nội dung tài liệu ở 124%. |

Không thấy card chồng nhau hay điều khiển đầu/thanh status đang hiện bị cắt trong tám ảnh tĩnh
này. Chưa chứng minh toàn bộ popup/menu có thể truy cập, chuyển trạng thái/clamp lúc resize,
glyph tiếng Việt native và hiệu năng nhiều trang. PNG là bằng chứng QA local ở thư mục ignored
`target/dot-workspace-qa-pictures.*`, tên `workspace-<width>x<height>-<light|dark>.png`,
không phải golden snapshot hay binary commit.

Để chạy lại từ checkout phát triển, chuẩn bị PDF mẫu **tổng hợp** đã build khớp trước (không
ngầm cấp quyền compiler/tải về) và renderer headless wgpu hoạt động. Dùng thư mục output ignored
mới, không dùng thư mục project đang mở:

```sh
cargo test --offline --locked -j1 --workspace --lib -- workspace_synthetic_dpi_keeps_localized_editor_and_compile_controls_reachable
mkdir -p "$PWD/target"
out=$(mktemp -d "$PWD/target/dot-workspace-qa-pictures.XXXXXX") || exit 1
WORKSPACE_PICTURES="$out" REQUIRE_SNAPSHOTS=1 cargo test --offline --locked -j1 --workspace --lib -- workspace_pictures --ignored --nocapture
```

## Phạm vi W01–W08 và thao tác thủ công còn lại

Toàn bộ test được nêu bên dưới nằm trong lần chạy chọn lọc 35 test đã đạt.
Nếu không ghi khác, test ở `crates/ui-egui/src/tests.rs` (`pdf.rs`, `pdf_pane.rs`,
`workspace.rs` cùng crate). Chúng kiểm bất biến riêng lẻ; chưa ký nghiệm thu W01–W08
đầu-cuối trên desktop native.

| Case | Bằng chứng headless/tự động | Nghiệm thu native/thủ công còn mở |
|---|---|---|
| W01 — chia panel và nhớ kích thước | `dragging_the_sidebar_closed_keeps_its_width_for_reopening` kéo chuột, viewport 1300→900→1300; `project_workspace_does_not_replace_global_layout_defaults`, `workspace_reopens_tabs_active_caret_layout_without_restoring_trust_or_source_text`; ảnh tĩnh bên trên. | Mở project mới, kéo cả hai thanh chia, thu/phóng cửa sổ; không che editor, clamp không ghi đè độ rộng ưu tiên. |
| W02 — thu/mở, giữ tab | `hidden_splitters_keep_restore_pending_until_each_panel_is_shown`, `collapsed_edge_handles_restore_the_current_projects_preferred_widths` (hai panel, action AccessKit ở mép), `workspace_preserves_closed_main_tab_order_and_per_tab_positions`, `workspace_active_tab_beyond_limit_and_recovery_caret_are_preserved`. | Kéo thu sidebar rồi mở bằng rail; double-click thanh chia PDF và mép thu gọn, kéo mở lại; dùng được cả hai handle, không đổi tab/thứ tự/nội dung/vị trí đọc. |
| W03 — chia cây/outline | `workspace.rs::splitter_sizes_roundtrip_and_old_snapshots_use_defaults`, `outline_and_breadcrumbs_follow_the_cursor`; cây và outline chia riêng ở ảnh. | Kéo tỷ lệ, ẩn/mở outline, đổi project và quay lại; kiểm cuộn độc lập và Reset layout ≈55% cây. |
| W04 — Focus và thứ tự ưu tiên Escape | `focus_mode_is_temporary_and_show_log_reopens_a_collapsed_preview`, `ctrl_k_opens_the_palette_without_editing_the_focused_editor`, `escape_dismisses_host_dialogs`, `pdf.rs::pdf_find_bar_closes_on_escape_and_resets_search`. | Gõ trong Focus, mở Find, Escape hai lần; lặp với Vim, palette và dialog. Overlay trên cùng nhận Escape trước; không sửa nguồn/build ngoài ý muốn. |
| W05 — đọc/zoom/resize PDF | `pdf.rs::manual_zoom_validates_percent_and_disables_fitting_even_at_current_scale` (số thập phân dấu phẩy/125, từ chối NaN/401), `workspace_pdf_view_waits_for_pages_and_clamps_page_after_load`, `deferred_workspace_page_keeps_zoom_and_fit_changed_before_load` (kích thước trang tổng hợp), `narrow_pdf_zoom_menu_scrolls_to_the_last_preset`; một trang `pdf_zoomed_in_stays_inside_its_card` và `pdf_at_400_percent_respects_the_texture_size_limit`; `unsaved_edits_mark_the_built_pdf_outdated_and_block_sync`, `an_adopted_pdf_is_unverified_and_export_asks_first`, `a_session_pdf_becomes_outdated_when_its_source_changes`. | PDF nhiều trang thật, 87,5/125%, giá trị sai, fit chiều cao/trang, resize vẫn giữ trang đọc; đo độ trễ kéo/cuộn và kiểm không render cũ. Ảnh một trang và kích thước trang tổng hợp chưa chứng minh được. |
| W06 — quay về log/PDF và nút build | Test Focus ở trên, `problems_view_shows_an_empty_state_and_switches_to_the_raw_log`, `pdf_pane.rs::log_search_marks_every_match_ignoring_case`. | Editor-only → shortcut Show Log, mở đúng tệp/dòng lỗi, trở về PDF; Stop vẫn hiện/dùng được khi build thật đã cấp quyền. |
| W07 — trust/import/lỗi compiler | `painted_toolbar_controls_answer_accesskit_clicks`, `overleaf_shortcuts_format_and_compile`, `rejected_build_keeps_existing_build_fingerprint`, `install_compilers_lists_then_confirms_with_the_exact_download`, engine `zip_import_writes_a_fresh_project_and_refuses_an_existing_folder`, build `reports_no_engine`, `no_output_cannot_reuse_a_previous_build`. | Project mới chưa tin cậy và nhập ZIP trên desktop, xác nhận build rõ ràng, compiler lỗi/sửa và thử lại; hướng dẫn thiếu engine và giữ PDF lần build thành công cuối. Không tự build hoặc tải về. |
| W08 — độ phân giải, ngôn ngữ, trợ năng | Tám ảnh đã kiểm; test bounds scale/ngôn ngữ tổng hợp bốn tổ hợp mới; `compact_toolbar_heading_is_accessible_and_formats_source`, `dialogs_raise_no_id_clash_on_their_first_frames`, `pdf.rs::pdf_pages_and_thumbnails_expose_accessible_names`. | Mọi kích thước/theme đích EN/VI ở native 100/125/150%; chuột, Tab/bàn phím, menu dài, IME tiếng Việt (fcitx5/IBus Telex), Orca/NVDA/VoiceOver thật. Xác nhận chữ, popup nằm trong khung và focus, không chỉ node AccessKit có tên. |

Các blocker phát hành riêng vẫn cần smoke cài đặt máy sạch và nghiệm thu crash/mở lại/autosave/
recovery thật ở UI Plan §1.2. Bản ghi này không đóng các blocker đó và không cấp quyền cài đặt,
biên dịch, đổi thiết lập hệ thống hay truy cập dữ liệu người dùng thật.

## QA headless nhiều trang bổ sung (W05)

Hai test `workspace_multipage_pdf_*` ban đầu được đánh dấu ignored và chỉ chạy rõ ràng trong
`crates/ui-egui/src/pdf/multipage_qa.rs` cần renderer wgpu offscreen hoạt động, PDF mẫu
tổng hợp khớp có sẵn và một bản lặp bốn trang của PDF đó. Đây là test/báo cáo bổ sung,
**không phải nghiệm thu W05 native**. Không gọi compiler, tải về, mở cửa sổ desktop thật,
thêm dependency hay dùng dự án người dùng. Bốn trang được parse/render thật nhưng có
cùng nội dung/kích thước; không phải corpus PDF lớn hoặc đa dạng. Test dùng bản sao
project tạm, tắt autosave, PDF lấy từ đĩa chưa được tin cậy (phải giữ Unverified) và
kiểm byte không đổi của toàn bộ nguồn/config đã sao. PNG là ảnh QA local ignored không
được ghi đè, không phải baseline mới.

Để chạy lại, trước hết cung cấp `sample/hello/main.pdf` đúng mẫu tổng hợp có sẵn
(một trang, không phải PDF người dùng bất kỳ). Với `pdfunite` đã có, chạy:

```sh
mkdir -p "$PWD/target"
out=$(mktemp -d "$PWD/target/dot-multipage-qa.XXXXXX") || exit 1
sample="$PWD/sample/hello/main.pdf"
pdfunite "$sample" "$sample" "$sample" "$sample" "$out/repeated-sample.pdf" || exit 1
WORKSPACE_MULTIPAGE_PDF="$out/repeated-sample.pdf" \
WORKSPACE_MULTIPAGE_PICTURES="$out" REQUIRE_SNAPSHOTS=1 \
  cargo test --offline --locked -j1 --workspace --lib -- workspace_multipage_pdf_ --ignored --nocapture --test-threads=1
```

Các test opt-in kiểm raster thật của trang hiện tại, mức 87,5% và 125%, điều hướng
trang hợp lệ gồm bấm nút toolbar, cuộn chuột ở 100% sau khi có texture qua ít nhất
ba trang, và thay PDF một trang mà không dùng lại kết quả worker đời cũ bị trễ.
Test cũng chọn fit chiều rộng/cao/trang ở trang 3, đổi viewport tổng hợp từ 1920×1080
xuống 900×600 và trở lại, và gửi thao tác kéo con trỏ thật trong harness tới thanh chia
bên phải, kiểm tái dùng raster khi kéo và ghi thay đổi trang đọc. Assertion vị trí đọc
thất bại là phát hiện QA, không phải lý do bỏ tiêu chí. Đợt test R0 ban đầu không sửa mã sản phẩm.

Báo cáo thời gian local cho median, p95, tối đa của bước UI harness và riêng
render/readback offscreen. Cả hai không gồm trình chiếu compositor native; báo cáo
profile development không phải ngân sách frame release tại UI Plan §5. Ghi lại máy/profile
và kết quả cụ thể khi báo cáo; không coi test ignored đạt hoặc ảnh tĩnh là bằng chứng
độ trễ cuộn native, giữ vị trí đọc bất kỳ, scaling OS, IME hay AT.

### Kết quả lần đầu (2026-12-24)

Trên pop-os Linux x86_64 (AMD Ryzen 5 5600H, Rust 1.99.1, profile development có
tối ưu, tắt debug info/incremental), base `e861728` cộng harness chỉ gồm test:
**1 đạt, 1 không đạt** trong 5,67 s (filter thư viện workspace, không chạy test khác).
Nguồn/config sao khớp mẫu tổng hợp của repo; `pdfunite` 24.02.0 nối fixture một trang
110.064 byte thành PDF bốn trang 464.079 byte, mỗi trang 612×792 pt. Không chạy
compiler hay cửa sổ native. Input tổng hợp 60 Hz và 1 pixel/point, Light/EN; kittest
tắt animation cuộn.

- **ĐẠT `workspace_multipage_pdf_navigation_raster_and_stale_generation`:**
  render cả bốn trang; texture thật 87,5/125%, bấm nút trước/sau ở toolbar, cuộn qua
  trang 1–4 ở 100% khi đã có texture; thay PDF một trang xóa state trang/texture trước
  và bỏ qua raster đời cũ cố tình gửi trễ trước barrier worker đời hiện tại. Texture
  trang fit đầu tiên sẵn sàng sau 223,72 ms, gồm tạo harness và đợi ổn định, không gồm
  trình chiếu native. Byte nguồn/config không đổi; không cấp tin cậy build, không dirty
  nguồn, PDF lấy từ đĩa vẫn Unverified suốt lần chạy.
- **KHÔNG ĐẠT `workspace_multipage_pdf_fit_resize_and_drag`:** sau khi chọn trang 3,
  cả fit chiều rộng/cao/trang đều nhảy đến trang 4 khi thu 1920×1080 xuống 900×600,
  rồi về trang 2 khi mở lại 1920×1080. Kéo thanh chia phải (PDF rộng 794→650 điểm
  logic) tái dùng raster scale cũ trong lúc giữ, nhưng trang đọc nhảy 3→4 và vẫn ở
  trang 4 sau khi thả. Đây là lỗi hồi quy vị trí đọc W05 lặp lại được, không phải lỗi
  renderer/cài đặt test. Cố ý giữ assertion cuối chặt chẽ. Resize đổi scale fit trong
  khi vẫn giữ offset cuộn dọc tuyệt đối; đây là nguyên nhân nghi vấn cần sửa sản phẩm
  riêng, không được vá trong đợt R0 này.

| Quan sát headless local | Số mẫu | Median (ms) | p95 (ms) | Tối đa (ms) |
|---|---:|---:|---:|---:|
| Cuộn 100% có texture, bước UI | 30 | 3,22 | 3,90 | 3,95 |
| Cuộn 100% có texture, render/readback | 30 | 53,04 | 59,35 | 59,79 |
| Kéo thanh chia thật trong harness, bước UI | 12 | 3,71 | 4,30 | 4,30 |
| Kéo thanh chia thật trong harness, render/readback | 12 | 52,37 | 62,87 | 62,87 |

Đã xem trực quan cả 12 PNG. Chữ mẫu được raster thật; ảnh rộng thấy rõ trang 2/4
sau resize và 4/4 sau kéo, ảnh hẹp có nhãn trang 4 và toolbar gọn. Editor/PDF vẫn
riêng card, cảnh báo lấy từ đĩa/Unverified vẫn hiện. Fit chiều cao ở bề rộng hẹp bị
cắt theo chiều ngang trong card cuộn riêng (không vẽ tràn lên editor). Số trang in
trong mẫu lặp luôn là 1; dùng ô/nhãn số trang của viewer và `current_page` của test
làm bằng chứng, không dùng số in đó. Bản thay một trang hiện 1/1. Không khẳng định
đạt ngân sách hiệu năng chung, W05 native, cài máy sạch, IME hay accessibility.
`run.log` lần đầu và `multipage-*.png` (gồm ca không đạt) giữ trong ignored
`target/dot-multipage-qa.*` để kiểm tra. Chưa smoke artifact gói hiện tại: binary
release cache cũ hơn base này.

### Sửa neo vị trí đọc R1 và chạy lại (cùng máy/fixture)

Sửa PDF nhỏ giữ hình chữ nhật trang lần đo cuối, offset lúc vẽ, viewport và scale
fit; khi hình học fit đổi, ánh xạ điểm đang đọc trên trang thật sang scale mới,
giữ khe cố định và chiều cao riêng từng trang trước nó. Tính cả cuộn chủ động ở
cuối frame thay vì hoàn tác. Điều chỉnh offset trong một frame được clamp vào miền
hợp lệ; nhảy trang rõ ràng, offset workspace/load chờ và zoom thủ công giữ luồng
riêng. Hình học ổn định không ép cuộn, load/clear bỏ hình học cũ không đổi kiểm tra
đời raster. Với trang cao thấp khác nhau, ưu tiên trang chứa tâm viewport (ở khe,
chọn mép giấy gần nhất).

Sau sửa, hai test opt-in ban đầu giữ nguyên và test hồi quy neo tương đối thứ ba
đều **đạt (3/3, 6,10 s)** trên cùng PDF tổng hợp bốn trang. Cả ba mode fit, lỗi
trang 3→4→2 ban đầu nay **3→3→3**, và kéo thanh chia thật 794→650 điểm cũng
**3→3→3** với tái dùng raster scale. Test thứ ba kiểm điểm đọc lệch tâm trang qua
resize lặp (trong sai số bốn điểm PDF do làm tròn pixel), cuộn chuột thật sau đó
không bị kéo trở lại, rồi nhảy trang rõ ràng cùng frame resize tại biên trang
đầu/cuối. Test đời raster cũ/điều hướng/zoom vẫn đạt. Lần chạy chọn lọc bổ sung
`cargo test --offline --locked -j1 --workspace --lib -- pdf --test-threads=1`
đạt 39 test (37 UI gồm unit ca trang hỗn hợp/offset cuộn/clamp mới, và hai test build
có sẵn khớp `pdf`; chúng dùng pdfLaTeX/công cụ bibliography đã cài chỉ trên fixture
tạm riêng). Ba test opt-in vẫn ignored trong lần đó. Harness nhiều trang tự nó
vẫn không chạy compiler, không đổi byte nguồn/config đã sao và không cấp tin cậy
build. Cả hai lần chạy không mạng/tải về hay GUI native.

| Quan sát chạy lại headless local | Số mẫu | Median (ms) | p95 (ms) | Tối đa (ms) |
|---|---:|---:|---:|---:|
| Cuộn 100% có texture, bước UI | 30 | 2,78 | 3,18 | 3,52 |
| Cuộn 100% có texture, render/readback | 30 | 49,22 | 50,97 | 51,25 |
| Kéo thanh chia thật trong harness, bước UI | 12 | 3,57 | 4,32 | 4,32 |
| Kéo thanh chia thật trong harness, render/readback | 12 | 49,24 | 54,49 | 54,49 |

Texture fit đầu sẵn sàng sau 218,52 ms gồm tạo/đợi ổn định harness. Đã xem toàn
bộ 13 PNG mới: ô trang ở ảnh fit rộng hiện 3/4, ảnh hẹp có nhãn trang 3, ảnh thả
thanh chia hiện 3/4 và hai card riêng; bản thay một trang vẫn 1/1, biên trang đầu
1/4. Cảnh báo Unverified vẫn hiện. Giữ artifact/log lỗi ban đầu riêng; lần mới ở
ignored `target/dot-multipage-qa-r1.*`, gồm `pdf-regressions.log`, `multipage.log`
và PNG. Đây là số đo headless profile development, không chứng tỏ cải thiện hiệu
năng chung hay đạt ngân sách frame release native. W05 đầu-cuối và ma trận nghiệm
thu native phía trên vẫn còn mở.
