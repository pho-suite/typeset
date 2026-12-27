# FAC-0 — bộ đo baseline tổng hợp chạy tường minh (R0)

[English](FAC0-BENCHMARK.en.md)

**Trạng thái: bộ đo và quy trình, chưa có kết quả benchmark.** Lát đầu tiên gồm unit test bộ sinh dữ liệu/báo cáo và smoke LaTeX ba trang trên harness ứng dụng thật, mặc định bỏ qua. Ma trận đo 100/200/300 trang đầy đủ **đang được lên kế hoạch**, chưa triển khai bộ chạy hoặc đo thực tế trong lát này. Không chạy compiler khi sinh fixture/lập báo cáo hay trong test/CI thông thường. Không đổi runtime, dependency, cài đặt, cache, quyền hay dữ liệu dự án người dùng. Xem [Fast Auto Compile](FAST-AUTO-COMPILE.vi.md) khi PR roadmap riêng được tích hợp.


**Checkpoint hiện tại (27/12/2026):** #126/#127 merge danh tính snapshot 3 trang đã kiểm, handoff capture đồng bộ có giới hạn, thư mục output riêng và parser/supervisor thuần độc lập. Gate tập trung 65 test (18 Rust + 47 Python), full 1.353 Rust + 2 test con, 0 lỗi, 41 ignore; cả hai CI xanh. Pilot snapshot/capture ignored thực tế và đủ sáu kiểm tra tương đương vẫn **NOT_RUN**: chưa chứng minh kênh thực thi công cụ/namespace trong sandbox hiện tại. Checkpoint verifier metadata thuần riêng đạt 54/54 synthetic, chưa merge, không đổi guard hay cấp quyền tool. Giữ guard owner UID0 nghiêm ngặt; không khẳng định chạy compiler/Poppler, đếm/lượt 100/200/300 trang hay thời gian/tài nguyên/native từ phần chuẩn bị. Smoke 3 trang #101 lịch sử vẫn chỉ là quan sát giới hạn (không p50/p95). Xem [trạng thái hiện tại](ROADMAP-STATUS.vi.md).

## Giao thức fixture bằng chứng ma trận dự kiến (chỉ dữ liệu tổng hợp)

Giao thức chỉ mã nguồn xác định đúng sáu ô pha dự kiến cho một engine/cấu hình (100/200/300 trang × pha lạnh từ bản đã lưu / pha ấm sau sửa đoạn văn), mỗi ô 20 quan sát pha đạt chuẩn: tổng 120 lượt pha candidate, tương đương 60 cặp chạy lạnh/ấm (20 cặp mỗi kích thước) và 120 build sạch độc lập cùng engine tương ứng từng pha. Pha ấm ràng buộc đúng kích thước/lượt của pha lạnh, generation hiển thị tăng và digest nguồn/PDF thay đổi. Đây là số dự kiến, không phải thực thi thật. Lượt thiếu là `NOT_RUN`; ô/receipt trùng hoặc ngoài phạm vi là lỗi, mã thoát tiến trình lỗi không thể biến dòng log thành kết quả đạt. Bộ đọc fixture riêng có giới hạn ràng buộc SHA-256 manifest cung cấp độc lập với chính xác byte log, exit và receipt đối chiếu, từ chối tệp thừa/liên kết, kiểm tra danh tính và metadata receipt. Digest đối chiếu là dữ liệu fixture tổng hợp: helper chưa xác minh nội dung PDF thật, độ đúng renderer/SyncTeX, nguồn gốc oracle thật hay hiển thị native. Giao thức luôn báo `complete=false`, không công bố timing; giao diện CLI smoke/matrix hiện có không đổi. Bộ chạy ma trận thật, pilot số trang, 120 lượt pha candidate đạt chuẩn và đo tài nguyên đều chưa chạy (**NOT_RUN**). Chạy engine/benchmark thật và oracle độc lập đầy đủ cần phạm vi riêng.


### Bước receipt văn bản pilot tiếp theo (chỉ mã nguồn)

Test ignored riêng `fac0_external_latex_pilot_text_receipts` dự kiến dùng cùng runner Linux offline biệt lập và fixture ba trang sẵn có, với xác nhận riêng `FAC0_RUN=approved-synthetic-offline-pilot-text-v1` chỉ sau review phạm vi chạy tường minh. Cùng bản build candidate/clean và đối chiếu layout `pdftotext` của smoke, nhưng xuất `FAC0_PILOT_TEXT_RECEIPT` gồm ID lượt chạy riêng, manifest byte nguồn lạnh dự kiến lấy trước Compile, manifest ấm dự kiến suy ra từ edit có kiểm soát trước yêu cầu/lưu, manifest byte candidate/clean khớp, và kiểm tra generation/fingerprint/tệp PDF hiện hành xuyên suốt oracle, SHA PDF trước/sau cùng văn bản tổng hợp trích xuất. SHA đường dẫn/phiên bản toolchain và config chỉ là metadata, không chứng thực compiler candidate; runner độc lập được review phải ràng buộc executable/phiên bản và mã thoát thật trước lần chạy thực tế. Không xuất timing `FAC0_SAMPLE`; vẫn phải giữ mã thoát thực tế của runner ngoài. Đây chỉ là receipt văn bản một phần, không phải oracle đầy đủ sáu nhóm: page box/vị trí chữ, raster, đích liên kết, SyncTeX và tương đương diagnostics chưa xác minh. Bộ tạo receipt chưa được chạy (**NOT_RUN**); contract fixture tổng hợp không thể nâng nó thành tương đương đầy đủ. Không thêm dependency hay runtime sản phẩm.

## Tái tạo đầu vào, không biên dịch

```sh
python3 -I -B scripts/test-fac0.py
python3 -I scripts/fac0-fixtures.py --generate --engine latex --pages 100
python3 -I scripts/fac0-fixtures.py --generate --engine typst --pages 300
```

Không có `--generate` thì chỉ hiện trợ giúp. Kích thước **3** (smoke), **100**, **200**, **300** (ma trận). Tạo `target/fac0-fixture-*/project` mới và manifest trong thư mục cha. Không nhận đường dẫn nguồn tùy ý hoặc dọn/xóa thư mục cũ; target là thư mục thật, không symlink. Manifest ghi phiên bản, seed công thức cố định, phiên bản zlib, tên tương đối, số byte và SHA-256. Tối đa 80 tệp, 2 MiB/tệp, 16 MiB tổng. Mọi dữ liệu đều tổng hợp. Article/Typst A4, nhãn trang duy nhất, heading đánh số, tham chiếu xa, thư mục tài liệu cục bộ, macro/import, ảnh PNG 64×64 cố định và ngắt trang tường minh xác định số trang **yêu cầu**, không bảo đảm PDF thực có đúng số trang. Phải kiểm tra baseline sạch đạt đúng số trang; edit reflow có thể đổi số trang. Không tải package hoặc công cụ; thiếu compiler thì báo thiếu.

## Smoke đầu tiên — chạy riêng sau FP3b, có duyệt

Test ignored cố ý chặn khi còn cơ chế quét staging cũ. Chỉ chạy trên main tích hợp đã review **sau FP3b**, môi trường Linux dùng một lần, biệt lập và không mạng. Mount chỉ repo/binary test và thư viện/compiler/font hệ thống cần thiết ở chế độ đọc, scratch target/HOME/XDG/TMP mới ghi được; không mount dữ liệu người dùng khác. Dùng sandbox độc lập như runner bubblewrap hiện có; biến xác nhận không phải bằng chứng đã sandbox. Không root, xóa cache hệ thống, tải xuống, vượt quyền hoặc shell escape. Không tự cài hay thử lại khi thiếu tool/thất bại. Giữ log mọi lượt chạy.

Test cần khai báo `FAC0_RUN=approved-synthetic-offline-smoke-v1`, `FAC0_ISOLATION=private-offline`, `FAC0_BUILD_SHA` (đúng SHA 40 ký tự của checkout đã duyệt), `FAC0_MACHINE` (nhãn OS/phần cứng ngắn, không riêng tư). Tạo thư mục thật mới `target/fac0-run-*`, đặt `FAC0_PRIVATE_ROOT` là đường dẫn canonical của nó. Mỗi HOME, XDG_CONFIG_HOME, XDG_DATA_HOME, XDG_STATE_HOME, XDG_CACHE_HOME, XDG_RUNTIME_DIR, TMPDIR là một thư mục rỗng riêng bên trong; đặt TMP/TEMP cho child tool. Giữ PATH/toolchain cố định, ghi phiên bản thật, thời gian/locale/epoch tái lập. Test kiểm tra phạm vi thư mục, sweep cũ đã bỏ, tên tệp tổng hợp chính xác, manifest/cap, không symlink, config cố định không shell escape, latexmk/pdfLaTeX/BibTeX/pdftotext có sẵn. Không nhận đường dẫn project từ người dùng. Đặt giới hạn wall/disk bên ngoài (một job, 120 giây/compile, cho hủy dọn xong; dừng cả runner biệt lập nếu không thoát). Lượt failed/timeout không phải kết quả thành công.

Build executable test theo Cargo offline khóa dependency **không thực thi test ignored**. Chỉ chạy đúng test đã tên sau trong runner được duyệt, giữ toàn bộ stdout/stderr (không chạy `--ignored` toàn workspace):

```sh
cargo test --locked --offline -j1 -p pho-typeset-ui-egui --lib --no-run
# Đặt TEST_EXECUTABLE là binary vừa build; LOG và EXIT_STATUS là
# hai tệp minh chứng riêng tư mới. Ghi đúng status của lượt chạy biệt lập.
(
  set -C
  set +e
  "$TEST_EXECUTABLE" --ignored --exact tests::vux0a_qa::fac0::fac0_external_latex_smoke --nocapture --test-threads=1 >"$LOG" 2>&1
  rc=$?
  printf '%s\n' "$rc" >"$EXIT_STATUS"
)
python3 -I scripts/fac0-report.py --mode smoke --run "$LOG" "$EXIT_STATUS"
```

Smoke dùng app logic/UI thật, frame headless 1366×768 scale 1, luồng Compile hiện có với fixture sạch đã lưu, sau đó insert thật qua Session vào một chương và autosave/build-on-save 1,5 giây hiện có. Trust chỉ trong phiên fixture đó. Đo thời gian thật, polling khoảng 20 ms cộng thời gian frame. Kiểm tra generation mới, fingerprint/file đúng, số trang và texture trang đọc hiện tại. Lượt compile sạch độc lập cùng engine, cùng byte đã lưu, kiểm nhãn ba trang, thư mục tài liệu, không tham chiếu chưa giải, marker edit, và text layout từng trang trùng chính xác qua pdftotext hiện có; hai bộ diagnostic không có Error. Thời gian oracle không cộng vào candidate. Smoke text/trang **không phải** đối chiếu PDF đầy đủ, độ trễ màn hình native hay kết quả tốc độ cache. Hai cell mỗi cell một quan sát (cold đã lưu và warm edit) có nhãn `smoke_only`, không p50/p95. Test lỗi, thiếu tool/sai số trang phải thất bại và giữ log. Mẫu cold đã in trước khi warm lỗi/thiếu chỉ là bằng chứng một phần, không phải smoke hoàn tất. Giữ exit status thật của runner biệt lập bên ngoài (gồm timeout/kill), không suy ra từ dòng Cargo; nếu bị ngắt trước khi ghi status, báo cáo không hoàn tất. Không tự gán 0. Texture-ready không chứng minh đã vẽ GPU/present vật lý; cần bằng chứng native riêng.

## Ngữ nghĩa đo và ma trận sau

Một đồng hồ monotonic mỗi lượt. Ghi lần edit cuối (hoặc t0 fixture cold đã lưu), quan sát save thành công, Running đầu tiên, build được chấp nhận khi poll, PDF được xác thực, texture trang đọc mới. `build_inclusive_ms` là duration worker Session cũ, gồm staging/compile/công bố output, **không phải** thời gian process compiler thuần. Queue/worker delivery là thời điểm quan sát, không tự suy ra timestamp nội bộ; chưa đo present native. Tách save-to-texture, edit-to-texture, PDF load sau build và texture. Warm là cùng phiên sau edit; baseline build ngoài vẫn luôn tạo staging mới, không flush cache OS. Cold là lần đầu trên fixture/tiến trình mới, không phải xóa cache đĩa hệ điều hành.

Lần duyệt/chạy sau mới phủ ma trận đã plan: ba kích thước × engine/backend ngoài đã cài × cold/warm × loại edit độc lập, n=20 lần thử/cell. Edit đầu/giữa/cuối, reflow, macro/import, nhãn/tham chiếu xa, bibliography/citation, ảnh đổi byte/tên/xóa, no-op, nhiều save liên tiếp, build lỗi, Stop/restart, đổi project. Luân phiên thứ tự, giữ warm-up riêng, không bỏ outlier hoặc tính fail/cancel bằng 0. So với compile sạch đầy đủ cùng engine và nguồn/config đã lưu: số trang/thứ tự/box, text/vị trí từng trang, raster DPI cố định trang thay đổi/xa, nhãn/citation/numbering/link, anchor SyncTeX, diagnostic cấu trúc chuẩn hóa. Chỉ bỏ metadata hợp lý không ảnh hưởng nội dung. Ghi nguồn/PDF/generation đúng, kiểm cả byte output cũ/hủy không ghi đè output chấp nhận sau, không chỉ nhìn UI. Retex là đánh giá opt-in biệt lập riêng, không thêm backend. Đo present native, CPU/RSS cả child, disk peak/cache/worker và giới hạn của ma trận đầy đủ vẫn cần thiết và chưa được smoke chứng minh.

Báo cáo JSON `FAC0_SAMPLE` khai báo schema/group, số trang yêu cầu/thực tế, timestamp, digest nguồn/PDF, attempt/outcome/oracle. Báo cáo nhận từng cặp log thô/tệp mã thoát số nguyên (0–255), giới hạn tối đa 16 cặp, 32 MiB/log, 16 byte/tệp exit status, 64 MiB tổng và 4096 mẫu. Từ chối symlink, tệp đặc biệt, tệp bị đổi/tăng trong khi đọc, mẫu trùng/sai định dạng/mốc thời gian ngược, claim sai và lượt thiếu; không mở FIFO chặn hoặc đọc vô hạn chỉ dựa vào stat trước. Smoke cần đúng một cặp log/status, exit 0, đúng cold/initial_saved rồi warm/leaf_paragraph_insert cùng identity và hai mẫu smoke_text thành công với nguồn/PDF generation mới. Thiếu pha/status lỗi hoặc khác 0 thì báo không hoàn tất (exit reporter khác 0), không tính metric smoke; log thô và mã thoát tiến trình thật là bằng chứng chính. Chỉ smoke complete=true mới báo hai thời gian quan sát, không percentile.

Báo cáo --mode matrix --run LOG EXIT_STATUS (lặp --run nếu nhiều tiến trình) chỉ tóm tắt cell đã thấy. Chỉ tính nearest-rank p50/p95 (thứ 10/19 với n=20) khi đủ hai mươi lượt/cell mang nhãn xác minh đúng và mọi mã thoát tiến trình đã cấp đều bằng 0. Cell lỗi/thiếu giữ log nhưng không claim percentile; bất kỳ mã thoát khác 0 đều vô hiệu metric tổng hợp. Chưa có manifest thực thi liệt kê đầy đủ cell kỳ vọng nên không bao giờ tuyên bố toàn bộ matrix đã hoàn tất. Kiểm tra schema/identity/status không độc lập chứng minh oracle hay nội dung PDF đúng.

## Thiết bị và giới hạn

Kiểm tra chỉ đọc Pop!_OS tại `13bf303`: Ryzen 5 5600H (12 luồng), ~15 GiB RAM, Pop!_OS 24.04, kernel 7.2.15; latexmk 4.83, TeX Live 2023 pdfTeX 1.40.25, XeTeX/LuaHBTeX/BibTeX, article/geometry/graphicx/hyperref/plain có sẵn, pdfinfo/pdftotext/pdftoppm/mutool/synctex có sẵn. Chưa thấy Typst trong PATH/thư mục managed-tool PHO: sinh fixture được, chưa thể compile/đo; không tự cài. Kiểm tra lại tool/font, phiên bản, filesystem, tải máy, sample và SHA tại thời điểm đo. Không claim số giây tuyệt đối hoặc 3OS.

R0 hoàn tác bằng revert scripts/test/docs; không migration. FAC-1/2/3 hoặc backend mới phải duyệt R2/R3 riêng, review/full security/CI theo quy trình hiện có.

## P1a hợp đồng kiểm tra layout ở mức mã nguồn (capture thực tế NOT_RUN)

`scripts/fac0-layout-contract.py` chỉ kiểm tra thuần bytes được cung cấp theo định dạng dự kiến của Poppler: `pdfinfo -f 1 -l 3 -box`, `pdftotext -bbox-layout -enc UTF-8` và ảnh PPM P6 RGB 8-bit 96 DPI cho từng trang. Không phải output đã thu được hay xác minh từ các binary hiện có. Hợp đồng yêu cầu đúng ba trang theo thứ tự, đủ năm page box, kích thước hữu hạn dương, rotation 0 của fixture cố định, cấu trúc flow/block/line/word có nội dung và toạ độ, marker đúng cold/warm, kích thước và bytes pixel giải mã chính xác. Chỉ chấp nhận khai báo XHTML cố định mà không truy cập bên ngoài; từ chối markup/DTD khác, số không hữu hạn, header ảnh không hỗ trợ, input quá giới hạn. Chuẩn hoá cách biểu diễn số thập phân, không làm tròn chênh lệch giữa candidate và clean; đối chiếu trực tiếp cấu trúc và bytes RGB. Giới hạn mỗi PDF 8 MiB, geometry 64 KiB, XML 1 MiB, PPM mỗi trang 4 MiB, 10.000 từ/trang. Test parser dùng fixture tổng hợp riêng, không chạy compiler.

Manifest và SHA-256 kỳ vọng phải do runner độc lập cung cấp, không lấy từ candidate: nguồn, fixture/config/toolchain, build, ID của candidate/clean và đường dẫn/phiên bản/digest tool. Validator kiểm tra tính nhất quán của các digest nguồn/PDF trước-sau được cung cấp, F01 Complete/build ID/display generation của candidate và status output; không thể xác thực nguồn gốc của bytes hay chứng minh tool thực sự chạy. Các digest output/check không phải kết quả benchmark. Mọi check execution vẫn `NOT_RUN`, kể cả link/reference/numbering, SyncTeX và diagnostics; luôn `complete=false`, `timing_ms=null` ngay cả khi fixture contract khớp. Không có kết luận correctness đầy đủ hay tăng tốc.

Entry ignored handoff capture, helper có giới hạn và supervisor thuần đã có mã test-only (#126/#127); chưa xác lập runner thực tế offline được ghim và review độc lập. Capture thực tế vẫn **NOT_RUN**. Đường dẫn cố định dự kiến `/usr/bin/pdfinfo`, `/usr/bin/pdftotext`, `/usr/bin/pdftoppm`; runner phải ghi executable/version/digest thực, giới hạn stdout/stderr/file, exit/timeout thực, hash nguồn/PDF trước-sau và liên kết đúng accepted display với capture. Tool/định dạng không hỗ trợ là blocker, không phải kết quả đạt. Không sửa smoke/P0 text pilot, ACK, schema receipt hay CLI hiện tại.
