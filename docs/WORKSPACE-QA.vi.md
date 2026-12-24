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
