# FP3c — Fast Auto Compile (biên dịch tự động nhanh)

[English](FAST-AUTO-COMPILE.en.md) · [Roadmap tính năng](OVERLEAF-FEATURE-ROADMAP.vi.md) · [SDLC an toàn](SECURE-SDLC.vi.md)

**Quyết định ngày 25/12/2026:** bổ sung Fast Auto Compile vào kế hoạch sản phẩm local-first, sau FP3. Đây là quyết định tài liệu R0, không cấp quyền triển khai cơ chế build, cache, quyền hay backend mới. FP3b vẫn là phần dọn cache sinh ra và build lại rõ ràng, phạm vi riêng; FP3c không mở rộng quyền xóa của FP3b.

**Mục tiêu:** soạn tài liệu LaTeX và Typst dài vẫn phản hồi nhanh, đưa bản PDF đúng của phiên bản vừa lưu lên màn hình sớm hơn. Giữ chính xác toàn tài liệu, an toàn dữ liệu và tài nguyên có giới hạn. Render trang nhanh không đồng nghĩa compiler nhanh; trang cũ hoặc tạm thời không được coi là bản vừa biên dịch.

## 1. Pipeline hiện có (main `23750955b7d5dc1c480c3b1f2976a9d19c291152`)

| Giai đoạn | Mã nguồn và hành vi hiện tại |
|---|---|
| Sửa → lưu → đặt build | `crates/ui-egui/src/lib.rs::{autosave_tick,save,request_build}`: autosave là tùy chọn riêng, đợi 1,5 giây sau thay đổi revision. Build-on-save mặc định tắt; autosave thành công chỉ tự build với dự án đã trust và không có draft phục hồi/tham chiếu chưa xử lý. Compile thủ công khi dirty vẫn theo luồng xác nhận/lưu cũ. |
| Hàng đợi/hủy | `crates/engine/src/lib.rs::{start_build_run,poll_build,cancel_build}`: một job đang chạy, tối đa một yêu cầu chờ mới nhất có thể bị thay; yêu cầu mới hủy job chạy, báo cáo cũ không được nhận vào model. Stop bỏ yêu cầu chờ. Phải rà riêng việc xuất file trong race/hủy; bỏ báo cáo cũ chưa chứng minh thao tác ghi file là vô hại. |
| Compiler ngoài | `crates/build/src/lib.rs::run`: mỗi lượt build dùng staging mới có marker; chủ ý không tin cache incremental/no-op chưa xác minh của latexmk. Engine TeX trực tiếp chạy nhiều pass có giới hạn và xử lý bibliography; Typst dùng CLI ngoài. Log, PDF và SyncTeX nếu có qua đường dẫn được kiểm tra. |
| Compiler thử nghiệm | `crates/tex/src/lib.rs`, `engine::start_build_with_policy`: worker retex opt-in chỉ cho LaTeX trên Unix hỗ trợ, sống qua các lượt build nên giữ được snapshot preamble; tắt download và kiểm tra confinement. Không mặc định, không phải worker Typst, không có trên Windows. |
| Xem trước | `crates/ui-egui/src/{pdf.rs,pdf_pane.rs}`: nạp PDF bất đồng bộ có giới hạn, định danh PDF/source được nhận và generation, render trang đang xem/thumbnail riêng; cache tối đa 24 texture trang/160 thumbnail, nhận generation mới thì xóa texture cũ. PDF tốt gần nhất và nhãn mới/cũ tách khỏi quyền sử dụng file hiện tại. |

Đây là kết quả đọc mã nguồn, không phải thời gian biên dịch đã đo hay nghiệm thu đa nền tảng.

### Cách các công cụ tham chiếu hoạt động (tài liệu chính thức rà ngày 25/12/2026)

| Sản phẩm/công cụ | Hành vi có tài liệu và bài học cho PHO |
|---|---|
| Overleaf | [Recompiling your project](https://docs.overleaf.com/getting-started/recompiling-your-project): tự biên dịch định kỳ sau khi sửa; Fast (draft) có thể bỏ ảnh, nên draft là chế độ chất lượng khác, không phải chứng minh tạo PDF cuối đúng nhanh hơn. [Clearing the project cache](https://docs.overleaf.com/troubleshooting-and-support/clearing-the-project-cache): cache file phụ sinh ra theo người dùng, xóa cache không tự build. [CLSI README](https://github.com/overleaf/overleaf/blob/main/services/clsi/README.md) công khai mô tả trạng thái compile riêng dự án được giữ lại; [quy trình editor/compile](https://docs.overleaf.com/on-premises/getting-started/microservices#editor-and-compile-process) mô tả đồng bộ cây tệp incremental với fallback full-sync. Đồng bộ tệp và giữ aux không chứng minh TeX chỉ biên dịch trang thay đổi, cũng không mô tả hết production hosted. Riêng tính năng [Current page preview](https://docs.overleaf.com/getting-started/recompiling-your-project#current-page) được Overleaf mô tả cho dự án Premium dùng pdfLaTeX với TeX Live 2025 trở lên: cuộn trang có thể kích hoạt compile trang đang xem, lỗi/tham chiếu ngoài trang đó có thể chưa hiện đầy đủ, và phải compile toàn tài liệu trước khi export/submit. Đây là preview giới hạn rõ ràng, không bảo đảm PDF toàn tài liệu đã chính xác. |
| latexmk / LaTeX Workshop | [Manual latexmk chính thức](https://tug.ctan.org/support/latexmk/latexmk.pdf) mô tả preview liên tục (`-pvc`), recorder (`.fls`) phát hiện dependency và chạy lại các tool cần thiết. [Cấu hình build LaTeX Workshop](https://github.com/James-Yu/LaTeX-Workshop/wiki/Compile) có trigger on-change/on-save theo recipe và dependency đã ghi. Học cách debounce/phát hiện dependency, không mặc nhiên tin .aux cũ hay incremental no-op. |
| Typst / Tinymist | [README Typst chính thức](https://github.com/typst/typst/blob/main/README.md) mô tả `typst watch` và biên dịch incremental giữa các lượt sửa, nhanh hơn khởi chạy compiler lại. [Cấu hình editor Tinymist](https://github.com/Myriad-Dreamin/tinymist/blob/main/editors/neovim/Configuration.md) mô tả refresh on-type và preview vùng nhìn thấy. Đánh giá riêng lợi ích giữ trạng thái tính toán với ưu tiên render preview; không suy ra TeX có cơ chế tương đương. |

Chỉ học workflow: đo trước, giữ build hợp lệ mới nhất, chỉ reuse trạng thái đã chứng minh và render trang đang xem sớm. Không sao chép runtime/source, không duyệt thêm dịch vụ ngoài, mạng, daemon chạy lâu dài hay backend mới qua kế hoạch này; tài liệu tham chiếu không phải kết quả benchmark PHO.

## 2. FAC-0 — đo đường cơ sở (bằng chứng R0)

Chỉ dùng fixture tái tạo được, sinh tại máy, không dùng dự án/source người dùng, tài khoản, download hay dữ liệu compiler riêng tư. Chốt generator/seed, engine, package, font, cấu hình, OS/phần cứng, chính sách cache và mã băm nguồn. Tạo bộ LaTeX lẫn Typst **100, 200 và 300 trang**, có chương, cross-reference/đánh số, bibliography/citation, ảnh xác định và macro/import đại diện. Dùng tool local hỗ trợ đã cài; thiếu engine thì báo, không tự cài. Chỉ chạy build synthetic trong môi trường benchmark cô lập được duyệt trust riêng.

Đo build cold đầu tiên (cache/worker riêng mới, ghi điều kiện cache OS) và các lượt sửa warm; một dòng cho mỗi engine/số trang/loại sửa/backend:

- sửa đoạn văn ở đầu/giữa/cuối, nhiều lần lưu liên tiếp; thay đổi dồn trang;
- sửa preamble/package/macro hoặc preamble/import/setting Typst;
- sửa citation/bibliography, thay byte/đổi tên/xóa ảnh, sửa cross-reference/label ảnh hưởng trang xa;
- no-op/Compile thủ công, Stop/chạy lại, build lỗi và đổi dự án.

Chạy cặp đối chứng cùng fixture, máy, engine; baseline là đường staging mới hiện tại. Ghi từng mẫu, tối thiểu 20 lần lặp mỗi ô đo; p50/p95 theo nearest rank kèm n, số lần hủy/lỗi, đỉnh CPU/RSS, dung lượng đĩa và hit/miss/invalidation cache. Báo cold/warm riêng. Tách mốc:

1. sửa cuối / lưu thành công revision cần đo (ghi riêng debounce đã có);
2. trì hoãn lập lịch/gom yêu cầu, worker bắt đầu và thời gian chờ hủy job trước;
3. compiler xong, artifact đúng được nhận;
4. nạp PDF/fingerprint, render trang đúng đang xem và hiển thị.

Chỉ số chính **từ sửa cuối đến PDF toàn tài liệu đúng đầu tiên hiện ra** với Auto Compile (lưu đến PDF với Compile thủ công), của revision đã lưu mới nhất tại viewport chọn. Báo thời gian compiler riêng để không gọi tối ưu render/cache là compiler nhanh hơn. Build bị thay thế, hủy hay lỗi không phải kết quả thành công tức thời. Ghi p50/p95 của lượt đúng cùng tỷ lệ thành công; chốt budget tốc độ/tài nguyên sau R0. Mục tiêu giảm rõ cả p50 và p95 khi sửa warm, không làm cold chậm hơn quá nhiễu đo; chưa hứa số giây tuyệt đối hay kết quả chưa đo.

## 3. Các phần triển khai được review riêng

| Phần / risk | Đề xuất triển khai hoặc đánh giá | Bằng chứng cần có / fallback |
|---|---|---|
| FAC-1, R2 | Cải thiện debounce/lập lịch mới nhất đã có, bỏ yêu cầu trùng revision đã lưu; Compile thủ công chạy ngay theo kiểm tra cũ. Không thêm ghi nền, không tự suy ra rút ngắn autosave. Một job chạy và một yêu cầu mới nhất chờ; hủy job cũ, Stop bỏ hàng đợi. | Burst save, dirty/recovery/reference/trust bị từ chối, Stop/hủy, lỗi, đóng/đổi dự án và yêu cầu chồng nhau. Chỉ kết quả hợp lệ mới nhất thành Current; outdated/lỗi/hủy phân biệt rõ. So p50/p95 end-to-end với FAC-0. |
| FAC-2, R2 | Ưu tiên render trang nhìn thấy của PDF mới đã xác minh; trì hoãn thumbnail/trang ngoài vùng xem có giới hạn. Chỉ nghiên cứu reuse raster khi chứng minh được đúng trang/nội dung, tài nguyên PDF phụ thuộc/font/ảnh, page box/rotation, scale/DPI và định danh renderer. Thiếu chứng minh thì render lại generation hiện tại. | Kiểm số/chỉ số/chọn trang, text/link/annotation/SyncTeX hiện tại, đổi ảnh và dồn trang, zoom/DPI, kết quả worker cũ. Cache hit không thể nâng PDF cũ hoặc map tương tác cũ thành mới. Giữ giới hạn PDF/texture/tài nguyên. |
| FAC-3, R2 | Nghiên cứu namespace cache build riêng do app sở hữu, có version theo định danh dự án/backend đã kiểm; một writer có lease, mỗi lượt vẫn có output staging mới cô lập. Chỉ tái dùng trạng thái sinh ra trong allowlist có xác minh dependency/command (source bắc cầu, import/package, font, bibliography/ảnh/config, toolchain/version/options/environment và generation thành công trước). Không tin no-op latexmk mù quáng hay nhập .aux người dùng tùy ý. | Trạng thái lạ, không hợp lệ, thiếu, nhiễm độc, hỏng hoặc từ lượt hủy là cache miss: thực sự build mới bằng staging và trust hiện tại. Cache riêng đã kiểm tách artifact ứng viên, nhận/rollback nguyên tử. Chứng minh tương đương clean build với mọi kiểu sửa, không chỉ văn bản. |
| FAC-4, quyết định R3 | Đánh giá worker Typst local chạy lâu dài nếu bằng chứng CLI/engine cho thấy cần; đánh giá snapshot preamble retex opt-in đang có so với LaTeX ngoài và clean build cùng engine. Đo nền tảng hỗ trợ, tương thích compiler, invalidation, vòng đời/confinement và license trước khi chọn. | Duyệt riêng backend/kiến trúc process mới, dependency/revision, thay quyền hay xác nhận. Không tự chuyển backend, không giảm sandbox; giữ fallback external clean build theo trust cũ. Báo rõ ngôn ngữ/nền tảng chưa hỗ trợ. |

| FAC-5, tùy chọn nghiên cứu Page Preview (phạm vi R2, quyết định backend R3 nếu cần) | Nghiên cứu chế độ **Page Preview** riêng theo ý tưởng Current page của Overleaf: với backend local đã xác minh hỗ trợ, cuộn có thể đặt yêu cầu compile tạm trang đang xem của revision mới nhất đã lưu, giữ cùng trust, debounce, hủy, giới hạn tài nguyên và cô lập. Hiện rõ nhãn chưa đầy đủ/cũ, điều kiện engine hỗ trợ và nút **Biên dịch toàn tài liệu** rõ ràng. Không hứa TeX nói chung chỉ cần compile một trang. | Đo thời gian từ cuộn/sửa tới trang tạm riêng; dùng fixture cố định so trang hiện tại với clean full build, gồm thay đổi ảnh hưởng tham chiếu xa, ảnh, đánh số và dồn trang. Ghi thiếu/sai khác; fallback build toàn bộ khi input không hỗ trợ, invalidation hoặc chưa chắc chắn. Kết quả partial không thay PDF toàn bộ tốt gần nhất, không thành Current của output đầy đủ, không cấp quyền SyncTeX/review/annotation/preflight hay export/submit. Không tự sửa nguồn/lưu ngầm, không dựng lại/sao chép implementation độc quyền. |

FAC-0 → FAC-1 → FAC-2 → FAC-3 → FAC-4 (FAC-5 là quyết định nghiên cứu tùy chọn riêng, sau baseline output đầy đủ đúng), mỗi phần duyệt một PR và reviewer độc lập. FAC-1 và FAC-2 có thể đánh giá riêng sau baseline; không phát hành cache trước khi chứng minh đúng. Output có thẩm quyền luôn cần compile toàn tài liệu đúng (TeX có thể nhiều pass): sửa chương/đánh số/bibliography có thể ảnh hưởng mọi trang. FAC-5 chỉ ưu tiên compile partial thật với backend được xác minh hỗ trợ và giao ước preview giới hạn rõ; nếu không thì ưu tiên render trang từ output đầy đủ đã kiểm.

Page Preview cần gắn ứng viên partial với generation source/build/viewport, hủy yêu cầu cuộn/sửa bị thay thế, giữ riêng PDF toàn bộ tốt gần nhất và tuyệt đối không ghép trang partial vào artifact chính thức. Đo từ sửa/cuộn đến trang tạm đầu tiên và tài nguyên là **chỉ số riêng** kèm tỷ lệ thiếu/sai; trang tạm hay partial đến muộn không tính vào thời gian PDF toàn bộ đúng của FAC-0. Cần compile toàn tài liệu rõ ràng qua luồng trust/source đã lưu cũ trước mọi export hoặc submit liên quan. Không bật tính năng/backend không chứng minh được các ranh giới này.

## 4. Nghiệm thu đúng đắn, bảo mật

Trong ma trận benchmark và kiểm thử hồi quy, với mỗi kết quả cache/incremental cần đối chứng bằng lượt **clean build cùng engine** từ byte đã lưu và cấu hình y hệt trong staging riêng mới. So số/thứ tự/page box, text PDF chuẩn hóa từng trang cùng vị trí, ảnh/raster của trang sửa và trang xa đại diện, reference/citation/đánh số/đích link, SyncTeX liên quan và diagnostics chuẩn hóa (chỉ bỏ metadata không xác định có lý do, không bỏ sai khác nội dung). So sánh lỗi/không khớp thì chặn reuse; dùng kết quả build mới hoặc báo lỗi. Subprocess thành công chưa chứng minh tài liệu đúng.

- Gắn ứng viên build/kết quả với dự án/root đã kiểm, fingerprint input đã lưu, ID yêu cầu và generation PDF được nhận. Kiểm lại trước publish/accept; job cũ/hủy/lỗi đến muộn không thay PDF tốt gần nhất, không nạp texture cũ vào generation mới, không biến PDF cũ thành file hiện tại được export. Giữ PDF tốt gần nhất vẫn đọc được kèm nhãn cũ/lỗi rõ, bảo toàn byte đã nhận và nguồn gốc source/sync/tương tác hiện hành.
- Không hạ trust, gate dirty/lưu/recovery/reference, shell-escape/confinement compiler, chính sách download, timeout, hủy rõ ràng của người dùng hoặc chặn trích xuất/path. Không tự compile dự án chưa trust hay draft chưa giải quyết; không tự lưu source chỉ để tối ưu.
- Giới hạn queue, CPU, RAM, đĩa, thời gian, nạp PDF, kích thước raster/texture và tuổi cache; ghi tài nguyên mỗi backend. Xác minh độc lập quyền sở hữu cache và lease, cả sau crash/đóng, thu hồi quyền, nhiều cửa sổ cùng dự án và thay đổi ngoài app. File lạ, tráo thư mục, symlink/junction/hardlink, thiếu lease, lỗi khóa hoặc manifest hỏng đều fail closed. Không xóa/ghi đè/đi theo path chưa xác minh; chỉ quy trình dọn mục đã kiểm là app sở hữu và được duyệt riêng mới được eviction. Source, file người dùng, output tốt gần nhất đã nhận, history/recovery và bí mật không phải cache bỏ được.
- Threat-check R2: input không tin gồm source/dependency, output compiler và manifest/path cache; đường thoát có thể là tráo path ngoài, publish cũ và reuse worker xuyên dự án; nguy cơ mất/lộ gồm ghi đè nội dung người dùng hay lộ cache; chứng minh fail closed bằng test private manifest hỏng, traversal/link/swap, nhiều writer, output bị ngắt/nhiễm độc, generation cũ/hủy và trust bị thu hồi. Giữ đường rollback về external build/preview staging mới hiện tại.

Mỗi phần triển khai cần duyệt phạm vi riêng, bốn câu threat-check, test dương/âm, reviewer độc lập, human CODEOWNERS và gate bảo mật/CI nguyên bản. Đổi dependency, backend, process/confinement, quyền/xác nhận build hoặc release là PR R3 riêng do người có thẩm quyền duyệt. Báo benchmark và nghiệm thu native kèm base/head và giới hạn; test synthetic không bảo đảm ba OS.
