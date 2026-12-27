# FAC3 R0 — Đánh giá cache biên dịch và fallback build mới

[English](FAC3-R0-CACHE-EVALUATION.en.md) · [Fast Auto Compile](FAST-AUTO-COMPILE.vi.md) · [Secure SDLC](SECURE-SDLC.vi.md)

## Phạm vi và bằng chứng đã đo

Đây là kết quả nghiên cứu bằng test, chưa triển khai cache. External builder vẫn tạo staging mới do chính lượt chạy sở hữu; không đổi compiler, dependency, cấu hình, quyền, công bố kết quả hay hành vi lưu source. Không được nâng PDF cũ thành kết quả mới hoặc nhập file auxiliary của người dùng để làm cache.

Source lịch sử chính xác `4518dae8fcc559f4bea78df467ef0b6cc666b5d1` trên main đã merge FAC2a `cadaea60a94fb4be4a7b8afd464c5c2347080f53`: một test synthetic Linux cô lập, **1 đạt, 0 lỗi, 0 bỏ qua**, mã thoát thực tế 0. `build::run` hiện có dùng đúng một fake direct engine được cung cấp rõ ràng; test không dò tìm hay gọi compiler TeX/Typst đã biết. Fake ghi file auxiliary và marker nội dung nhỏ vào staging thuộc lượt chạy. Byte marker không phải PDF có thể render.

| Ca kiểm thử | Trạng thái auxiliary ban đầu | Nhánh ổn định đã quan sát |
|---|---|---|
| Builder build mới thực tế, fixture V0 | Thiếu | A, pass 2 |
| Builder build mới thực tế, fixture đã sửa V1 | Thiếu | B, pass 2 |
| Mô phỏng fake riêng, cùng V1 (đối chứng sạch) | Thiếu | B, pass 1 và 2 |
| Mô phỏng fake riêng, cùng V1 | Seed A được sinh chính xác từ lần trước | A, pass 1 và 2 |

Hai mô phỏng chạy cùng fake executable, thư mục làm việc, đối số ngoài staging và môi trường được đặt rõ như lượt direct build thực tế, nhưng trong hai staging riêng do test sở hữu. Đối chứng sạch khớp builder build mới thực tế. Mỗi mô phỏng đều thoát 0 hai lần, lặp lại đúng byte auxiliary và marker của nhánh, không báo cần chạy lại; tuy nhiên hai kết quả ổn định khác nhau trên cùng byte V1. Auxiliary trước đó, marker ở thư mục riêng không liên quan và byte source giữ nguyên; marker mô phỏng không được công bố. Xem `crates/build/src/fac3_r0.rs`, test `fac3_r0_stable_seeded_simulation_is_not_clean_equivalence`.

Đây là phản ví dụ logic có kiểm soát: chỉ ổn định và thành công chưa chứng minh tương đương clean build. Test không xác lập hành vi TeX thật, không chứng minh tool thật chỉ đọc staging, không đo tỷ lệ cache hit và không khẳng định cache làm biên dịch nhanh hơn.

## Điều kiện đủ và fallback

Cơ chế hội tụ số pass có giới hạn hiện tại của direct engine không phải bằng chứng dependency. External plan đã trust có thể sử dụng cấu hình latexmk và môi trường; fingerprint source F01 chỉ là bằng chứng freshness, không phải snapshot đầy đủ có xác thực dependency. Một file recorder riêng lẻ không chứng minh đầy đủ các lượt đọc động, ứng viên tra cứu thiếu/mới, package/font hệ thống, môi trường, thời gian hoặc subprocess.

Vì vậy luồng build mới hiện có vẫn là fallback và là luồng external build duy nhất. Mọi đề xuất cache sau này phải gắn dự án/main/backend đã xác minh và yêu cầu đang hoạt động, input đã lưu và bằng chứng dependency chính xác, định danh executable/toolchain, command/options/environment thực tế và trạng thái sinh ra thuộc app, đã kiểm theo allowlist, với một lượt chạy mới. Không tin no-op latexmk, PDF/SyncTeX/log cũ, auxiliary tùy ý của người dùng hoặc manifest chưa xác minh như kết quả hiện tại thành công. Bằng chứng không rõ, thay đổi, thiếu, không hợp lệ, bị hủy hoặc lỗi là cache miss; giữ trust, gate dirty/recovery/reference, hủy và cơ chế Session công bố kết quả hiện tại. Seed riêng trong một Session nếu được chứng minh sau này không phải cache đĩa chia sẻ bền vững hay quyền backend mới.

## Đánh giá tiếp theo — CHƯA CHẠY

Nghiên cứu khả thi synthetic với engine thật giống nhau cần phạm vi và review riêng. Dùng byte đã lưu và cấu hình thực tế tương đương trong staging build mới và staging giả định có seed độc lập do test sở hữu, kèm bằng chứng dependency/command đầy đủ đã kiểm. Với từng cặp kết quả đủ điều kiện, so số/thứ tự/page box, text PDF chuẩn hóa và vị trí, raster của trang sửa và trang xa đại diện, citation/reference/đánh số/link, SyncTeX và diagnostics chuẩn hóa. Chỉ bỏ metadata không xác định có lý do cụ thể, không bỏ sai khác nội dung.

Ma trận phải gồm sửa đoạn nhỏ và dồn trang, preamble/package/import, bibliography và cross-reference, thay đổi ảnh/font, tra cứu dependency thiếu/mới, thay đổi tool/options/environment và cấu hình, hủy/lỗi, đổi dự án và nhiều owner đồng thời. Kết quả không rõ hoặc không khớp vẫn build mới. Đo cold/warm và tài nguyên của các ca đúng đã đối chứng riêng với FAC0 trước khi đề xuất reuse. Test R0 này chưa chạy hay xác lập tương đương engine thật, ma trận hiệu năng, runtime reuse đủ điều kiện, nghiệm thu native hoặc cache bền vững.

Input của test là source/trạng thái synthetic do test sở hữu và receipt tiến trình fake; ranh giới là builder build mới hiện có so với seed giả định cô lập, không thêm quyền sản phẩm. Nguy cơ được đánh giá là output sai khi coi hội tụ là bằng chứng. Quyền sở hữu cache/dependency thật bị lỗi, tráo, cũ hoặc chưa xác minh và việc nhận kết quả runtime vẫn cần bằng chứng âm/dương riêng. Đánh giá này không duyệt đổi runtime cache, backend, dependency hay quyền.
