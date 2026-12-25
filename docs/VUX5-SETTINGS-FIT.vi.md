# VUX-5 Settings — R1 vừa khít ở compact

[English](VUX5-SETTINGS-FIT.en.md) · [R0 đã đo](VUX5-SETTINGS-R0.vi.md) · [Manifest R0 lịch sử](VUX5-SETTINGS-R0.manifest.json) · [Manifest bằng chứng R1](VUX5-SETTINGS-FIT.manifest.json)

**25/12/2026 — hoàn tất bằng chứng test tập trung, geometry đối chiếu và raster thật; chưa chạy gate tích hợp/CI.** Parent R0 đối chiếu `fd4ee2d602736083d8bc617d22148da46beea2fb` (harness trước chạy thật `77679003874012f9a1307b68119d43576dff97bd`); R1 chạy chính xác `05ceade60750c8072b533a6f829f006a1c2b7948`, tree `7e8e4943dcce64528e08d8bca4de48af835a2f2f`. R0 lịch sử có 168 rect control cột phải và 72 rect Save bị cắt tại 900×600; ở sáu cấu hình VI Compiler, cả ba công tắc và Save không có giao phần hiển thị. Tài liệu, bằng chứng test và manifest R0 giữ nguyên.

## Thay đổi

Chỉ đổi tỉ lệ trần chiều rộng ContentCapped của overlay Dialog Settings hiện hữu từ mặc định 0,8 sang 0,9 riêng (tối đa 810pt ở 900pt). Tỉ lệ chiều cao vẫn 0,9; giữ fit nội dung tự nhiên, style, padding, cột, handler và cấu hình hiện hữu của mọi hộp thoại khác. Loại lỗi cắt mà không ép wrap/rút gọn mới hoặc đổi layout pane workspace, theme, engine, preferences, nguồn, keychain hay persistence. Tại 900×600, hộp thoại thật vừa 737pt trong 66/72 quan sát trang bình thường và 806,625pt trong sáu quan sát VI Compiler, đúng fit tự nhiên của cấu hình rộng trước đó, thay trần 720pt cũ.

## Kiểm tra thực tế

| Kiểm tra | Kết quả |
|---|---|
| Geometry tương tác nghiêm ngặt | **168/168** quan sát sáu tab trên 28 cấu hình EN/VI sáng/tối 900×600/1024×768 @100/125/150%, thêm 1920×1080 @100%. Cả 476 rect control trang, 336 footer và 1008 nav có geometry tương tác đầy đủ theo dung sai làm tròn 0,5pt hiện hữu, so với 168 control +72 rect Save bị cắt ở R0. Cả 18 công tắc từng không tiếp cận được và sáu rect Save từng hoàn toàn không thấy ở VI Compiler compact nay có geometry đầy đủ; chỉ quan sát Save, không kích hoạt. |
| Paint thật | **0** galley chữ bị cắt trong nội dung modal, control, nav và footer bắt buộc đã quan sát. 60 galley Save, sáu giá trị VI Compiler và mười hai câu Reference từng bị cắt nay vừa. Assertion nghiêm ngặt nhận diện riêng Rect paint track/thumb công tắc thật, Path ba điểm mũi tên sau select và mặt trường nhập/footer thật với AT/widget bounds: 840 face, 336 track, 456 thumb và 168 arrow shape ở nhóm bình thường, đều trong clip thật. 16 quan sát biến thể có thêm 48 face, 48 track, 50 thumb và tám arrow shape trong clip. Caption nav Reference VI rút gọn có chủ ý như cũ, AT name và widget đầy đủ; không rút gọn mới. |
| Ý nghĩa biến thể | **16/16** thiếu từ điển, AI không khả dụng, Typst và pdfLaTeX: disabled/enabled giữ nguyên, cả 32 control trang và 32 rect footer biến thể vừa đầy đủ (gồm 16 bounds Save từng bị cắt). Không tính nhãn status Typst trùng tên ở nền ngoài modal thành paint modal. |
| Luồng bản nháp thật | **8/8** luồng. Ghi **112/112 click control vật lý với geometry đầy đủ, hover/kích hoạt thật**, không click giao phần, không AT recovery vì không có hit (R0: 68 đầy đủ, 42 giao phần, 2 no-pointer recovery). Hai thao tác Stop-on-error VI compact từng không tiếp cận được nay click vật lý đầy đủ. 88 đường AT/bàn phím/focus và popup, giá trị bản nháp thật, hai Cancel/hai Close-child thật/bốn Escape đầu tiên đóng hộp thoại, mở lại giả lập và Cancel thật sau khi mở lại đều đạt. Không kích hoạt Save. Live preferences, nguồn/revision/dirty, cây file recovery/settings registry riêng cùng PDF đã chấp nhận/trạng thái build không đổi. |
| Test tập trung/hồi quy | Wrapper nghiêm ngặt cách ly **1 pass / 0 fail / 1 ignored** (child nội bộ đúng được gọi), 27,65 giây. Wrapper quan sát R0 chạy lại 168/16/8 PASS, 27,28 giây; ba hồi quy an toàn cũ (layout roundtrip, merge trạng thái key giả lập, VUX1 button faces) PASS và Clippy workspace all-target nghiêm ngặt PASS, 23,64 giây (inventory UI 499). Hai wrapper bình thường cố ý giữ vai trò quan sát/nghiêm ngặt; wrapper nghiêm ngặt mới thêm một test bình thường và một child ignored nội bộ. |

Thiết lập giả lập như R0: Host Settings app thật, LineEditor/PDF/fixture LaTeX hoặc Typst riêng và chỉ Preferences/trạng thái AI hư cấu tường minh. Child đúng sở hữu thư viện test riêng mới theo PID, không home thật, key provider hay DBus session thật. **Không gọi đường mở Settings live** (có thể đọc env/keychain thật cả ở tab ngoài AI), Save, Remember/Forget key, Send, mở/chọn local-reference, compiler thật, dữ liệu người dùng/mạng hoặc persistence thiết lập thật. So sánh và xác minh sau mọi tương tác liên quan; không nới đường đi. 28 lần thử wheel AI thật vẫn có dịch chuyển Model bằng 0; không tuyên bố cuộn tới cuối.

## So sánh đối chiếu

- **96/96 quan sát rộng hơn (1024/wide) giống chính xác**, bao gồm focus AT/egui/Craft giữ lại, rect AT/widget, paint, clip thật, quyền tương tác, disabled/selected, footer, nav và số đo sau wheel. Chỉ chuẩn hóa `node`/`id` tạm thời và trường `control_ink` mới riêng R1; không loại focus hoặc geometry. Cả hai JSON chuẩn hóa, sắp key, SHA256 `eb0bbc4530f7053cf5698ec6c56dc0140af025e3e3bf23471fba4f82f181d17c`.
- **40/40 ảnh WGPU/Vulkan lavapipe thật đối chiếu**, 14,65 giây. Đúng cùng ID plan/kích thước logical/vật lý, cả bảy file fixture giống từng byte. Hai ảnh AI wide giống từng byte PNG và pixel RGB. Cả 38 ảnh compact đổi như dự kiến (4,81–13,66% pixel RGB toàn khung); bbox pixel đổi nằm trong hợp bounds modal trước/sau cộng biên bóng hiện hữu tối đa 16pt. Xem trực tiếp cả 40 ảnh xác nhận chevron select, công tắc, Save và mô tả Reference từng bị cắt nay vừa ở sáng/tối EN/VI, gồm biến thể disabled và scale. Không đổi palette tím/sáng-tối, workspace bên dưới hoặc pane bo góc tách biệt; không cập nhật golden.
- Manifest đối chiếu ghi hash ảnh và geometry cả trước/sau, kích thước/count pixel/diff bounds thực tế, hash fixture, log thô và patch mã chạy chính xác. PNG/JSON giả lập thô chỉ nằm trong thư mục target ignored riêng, không commit.

Tái hiện trong môi trường offline cách ly đã duyệt (HOME/XDG/TMPDIR riêng, không biến provider hoặc DBus thật, một job, lavapipe cho raster):

    REQUIRE_SNAPSHOTS=1 cargo test --workspace --lib --locked --offline -j1 vux5_settings_fit_r1_actual_controls_isolated -- --test-threads=1 --nocapture
    mkdir -p target
    export VUX5_SETTINGS_PICTURES="$(mktemp -d "$PWD/target/vux5-settings-XXXXXX")"
    chmod 700 "$VUX5_SETTINGS_PICTURES"
    REQUIRE_SNAPSHOTS=1 cargo test --workspace --lib --locked --offline -j1 vux5_settings_r0_pictures -- --ignored --test-threads=1 --nocapture

Không đặt UPDATE_SNAPSHOTS. Dùng cùng entry raster để có ID đối chiếu trên mã trước/sau đã chạy. Không tuyên bố hành vi Save/key/provider/reference thật, native WM/IME/AT, nghiệm thu ba hệ điều hành hoặc gate tích hợp/CI.
