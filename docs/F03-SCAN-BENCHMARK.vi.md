# F03: đo hiệu năng scan project (quy trình đo)

[English](F03-SCAN-BENCHMARK.en.md) · [Kế hoạch UI](UI-PLAN.vi.md)

**Quy trình và kết quả, 24/12/2026.** Mốc source `7402403a5b41c4ca3eef1863450077ab0593c5b6`
(main PR48). R0 chỉ đo; đã ghi kết quả local bên dưới. Không tăng cap scan, chuyển scanner sang worker hay đổi
đường xử lý source/recovery trong việc này.

## Phạm vi đo

Dùng nguyên test ignored `crates/project/src/lib.rs::tests::scan_timing`.
Mỗi lần chạy độc lập tạo project tổng hợp tạm riêng cho 100, 1.000 và 3.900 file `.tex`
nhỏ trong `sections/` cộng một `main.tex` (tổng **101, 1.001, 3.901** file).
Việc tạo/xóa fixture, build Cargo và khởi động tiến trình không nằm trong hai timer.
Timer đo `Project::open` (gồm tìm main, scan, xử lý config) và `Project::refresh_files`
trên đối tượng đó. Open ngay sau khi tạo file; refresh ngay sau open. Đây là đo **warm ngay
sau khi tạo**, không phải cold-cache hay I/O chậm/ổ mạng đại diện. Không suy trực tiếp
ra thời gian preflight/fingerprint/session/giao diện hay độ phản hồi cửa sổ.

Cap là **4.000 file được đưa vào danh sách**, không phải 4.000 file filler: guard trong
`walk` chặn thêm file khi `files.len() >= 4000`. Test
`scan_limit_is_an_error_not_a_partial_file_list` đã kiểm 13 cấp sâu và danh sách có sẵn
4.000 phần tử khi thêm file nữa. Test tạm riêng trên đĩa phải kiểm project thật 3.999 filler
+ main: open và refresh đều thành công, đúng 4.000 mục; thêm một filler: cả hai báo
`ProjectError::ScanLimit`, danh sách bộ ba path/relative/kind cũ của project giữ nguyên chính xác. Chỉ sửa cây file tổng hợp
riêng, không tăng cap.

## Quy trình tái lập (Linux)

1. Dùng worktree riêng đã được cho phép tại đúng source review. Chờ hai Cargo target khác
   không còn build/test. Xác nhận mount thực bằng `findmnt -n -T <private-fixture-parent> -o TARGET,FSTYPE`:
   dùng ổ NTFS local của project (thư mục tạm dưới `target/` đã ignore, không dùng project cá nhân)
   và `/dev/shm` chỉ khi thực sự là tmpfs. Không buộc bỏ cache, remount, ép ứng dụng khác dừng,
   dùng root/sudo hay đọc file tài liệu của người dùng.
2. Build một executable test release:
   `CARGO_TARGET_DIR=<isolated-release-target> cargo test --release --locked --offline -p pho-typeset-project --lib --no-run --message-format=json -j1`.
   Chọn `compiler-artifact` của target `pho_typeset_project` có `profile.test=true` và
   `executable` không null; lưu log Cargo. Ghi base SHA, SHA-256 binary, rustc/cargo, kernel,
   CPU/số luồng, kiểu filesystem và tải tổng thể lúc đo.
3. Chỉ dùng thư mục protocol target riêng đã kiểm chứng và ignore làm nơi chứa fixture/output NTFS. Trên mỗi filesystem tạo một thư mục cha tạm, riêng (dùng `mkdtemp` hoặc
   `tempfile.TemporaryDirectory`; kiểm UID hiện tại và mode 0700). Chạy
   `TMPDIR=<that-parent> <test-executable> tests::scan_timing --exact --ignored --nocapture --test-threads=1`
   một lần warm-up rồi **20 lần đo**. Luân phiên NTFS→tmpfs, tmpfs→NTFS; mỗi lần chạy có
   ba cỡ file. Mỗi lần test tự tạo cây mới; không giữ fixture, không bỏ mẫu chậm.
   Lưu stdout/stderr (gồm phần output trước khi timeout); test lỗi, thiếu/trùng dòng, đơn vị không đúng hay so sánh
   thiếu mẫu thì báo không hoàn chỉnh, không âm thầm lấy số khác. Nhãn timing là số *filler*.
4. Đổi Duration của Rust về mili giây; với mỗi filesystem/tổng file/metric, sắp 20
   số đo. Percentile nearest-rank lấy thứ hạng từ 1 là `ceil(p × n)` (n=20:
   p50 là thứ 10, p95 thứ 19). Giữ warm-up riêng trong CSV thô; ghi n, min, max, p50,
   p95, không loại mẫu tùy ý. Chạy test cap riêng sau timing và lưu output trên cả
   hai filesystem; sau đó chỉ xóa source test tạm và thư mục fixture do mình tạo.
   Không test nào đổi file production, giới hạn hay setup.
5. Ghi kết quả vào hai bản EN/VI này kèm source SHA, cách đo, bằng chứng và kết luận.
   Nếu thực tế khác quy trình, báo đúng n, filesystem và điều kiện; không gọi tmpfs là ổ đĩa.
   Chỉ giữ bằng chứng tổng hợp ở target local đã ignore, không commit project/path/key
   riêng hoặc log người dùng.

## Kết quả / quyết định (24/12/2026)

**Đã đo:** source gốc `7402403a5b41c4ca3eef1863450077ab0593c5b6`; release
`cargo test --no-run --locked --offline -j1` trên máy Linux local, Rust/cargo 1.99.1,
kernel 7.2.15-76070215-generic x86_64, AMD Ryzen 5 5600H 12 CPU logic, RAM khả dụng
toàn máy khoảng 15 GiB. Mount kiểm chứng: `/mnt/data` NTFS3 trên ổ NVMe local,
`/dev/shm` tmpfs. Các target build/test khác của project rảnh lúc build và đo;
không kiểm soát tải của hoạt động khác (load average 1/5/15 phút trước
2,13/2,47/2,90 và sau 2,20/2,47/2,89). Đủ 20 lần đo luân phiên trên mỗi filesystem,
mỗi bên có một lần warm-up trước đó, cùng hai test cap thật. Đơn vị mili giây, mỗi ô
là **min / p50 / p95 / max**, làm tròn 0,001 ms. Giữ đủ 20 mẫu thô mỗi dòng,
tính lại nearest-rank độc lập từ CSV.

| Filesystem | Tổng file đưa vào danh sách | n | Open min / p50 / p95 / max (ms) | Refresh min / p50 / p95 / max (ms) |
|---|---:|---:|---|---|
| NTFS3 | 101 | 20 | 0,931 / 0,974 / 1,075 / 1,255 | 0,166 / 0,172 / 0,226 / 0,567 |
| NTFS3 | 1.001 | 20 | 8,948 / 9,269 / 9,528 / 9,575 | 1,263 / 1,377 / 1,533 / 1,536 |
| NTFS3 | 3.901 | 20 | 35,885 / 36,142 / 37,345 / 37,509 | 6,002 / 6,086 / 6,566 / 7,812 |
| tmpfs | 101 | 20 | 0,800 / 0,814 / 0,929 / 1,053 | 0,125 / 0,128 / 0,165 / 0,220 |
| tmpfs | 1.001 | 20 | 7,479 / 7,762 / 8,227 / 8,339 | 0,820 / 0,859 / 0,918 / 0,938 |
| tmpfs | 3.901 | 20 | 29,705 / 30,382 / 31,930 / 32,696 | 3,364 / 3,707 / 4,033 / 4,319 |

**Cap biên thật:** một test pass trên NTFS3, một trên tmpfs. 3.999 filler + main:
open và refresh trả chính xác 4.000 file đưa vào danh sách. Thêm file thứ 4.001:
cả hai trả `ScanLimit`; giữ đúng danh sách bộ ba path/relative/kind theo thứ tự cũ.
Đã xóa source test tích hợp tạm và cây file tổng hợp; không sửa code production,
test cố định, dependency hay cap.

**Bằng chứng:** 120 dòng đo (ba cỡ × 20 × hai filesystem), sáu dòng warm-up,
42 log chạy timing và hai log cap. Kết quả tổng hợp local-only nằm trong target
đã ignore `target/dot-f03-protocol-n8aucd4h/run-02/` (CSV, summary, metadata máy, từng log).
Lần thử đầu chỉ warm-up, chưa tính mẫu đo: parser chặt chẽ từ chối prefix của libtest
ở dòng in đầu. Giữ output thô ở `run-01/`; chỉ bổ sung nhận diện đúng prefix đó, vẫn
từ chối dòng thiếu/trùng và đã kiểm bằng log thô. Hai binary test release y nguyên.
Bắt đầu lại một so sánh đầy đủ với warm-up mới; không bỏ mẫu nào trong lần báo cáo.
SHA-256 runner `7da97f8aa3091f162b6b43152543c631da48799fd030121caefbbd7f6cffaa2a`;
binary timing `8d293d532ae3457949790ca04038ccd1543e8910fa5accb4718732f9a4bb85bc`;
binary cap `5de5a2f9a0ed6334f514419ba5477178522daa9a3ed8cd4f090141906ce1dfc7`;
CSV `0451194b98527d894bdf64bb5580d40d58a38675c3088dbef478be9bc2c5bc1f`;
summary `a57959ca01d782a5d0f078f43e6f9eb4533dcb6a8130272703f70979b6a381dd`.
Profile máy và hash xác định lần đo này, không khẳng định nhiều nền tảng tương đương.

**Quyết định:** hoàn thành phạm vi chỉ đo; giữ cap và scanner hiện tại. Gần cap trên
NTFS3, open p95 khoảng 37,3 ms (khoảng 2,2 khoảng thời gian của màn hình 60 Hz), refresh
p95 khoảng 6,6 ms; tmpfs tương ứng khoảng 31,9/4,0 ms. Nên đo riêng đường open/resume
thực trên luồng UI và những lần scan lặp của fingerprint F01 bằng project tổng hợp
trước khi chọn thiết kế chạy nền có hủy; hai timer thư viện chưa chứng minh editor bị
khựng. Filesystem thực sự chậm/ổ mạng, cold-cache và tốc độ UI native **chưa đo**.
Nếu có căn cứ tối ưu sau đó đụng `crates/project` hoặc ranh giới trust, lập PR R2 riêng,
duyệt threat review/test âm. Số đo này không cấp quyền tối ưu hay tăng cap.
