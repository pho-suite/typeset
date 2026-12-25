# VUX-0b4 — Baseline Dashboard

[English](VUX0B-DASHBOARD.en.md) · [Manifest](VUX0B-DASHBOARD.manifest.json) ·
[Roadmap giao diện](OVERLEAF-UX-ROADMAP.vi.md)

**25/12/2026 — bằng chứng R0, chưa nghiệm thu native.** Kiểm thử
Dashboard thật qua shell ứng dụng (thanh tiêu đề tích hợp giả lập),
trên main PR71 `ed282ebe8b3b51252edf4578e6d5c5fcfeb5513c` và đúng
harness chỉ dùng trong test `ae1166eebfc645854241043a395813f764a3a55b`.
Mọi số đo dưới đây giữ nguồn gốc lần chạy đó; tích hợp test sau này
và phần runtime VUX-3a riêng không phải lần chụp R0 mới.

## Số đo và thao tác thực tế

| Nhóm | Ma trận | Đạt/quan sát |
|---|---|---:|
| Có dự án, cửa sổ gọn | 900×600, 1024×768 × 100/125/150% × EN/VI × sáng/tối | 24/24 |
| Có dự án, cửa sổ rộng | 1920×1080 × 100% × EN/VI × sáng/tối | 4/4 |
| Thao tác con trỏ | 900×600 và 1920×1080, 100%, EN/VI, sáng/tối | 8/8 |
| Giữ phiên chưa lưu → Resume | 900×600, 100%, EN/VI, sáng/tối | 4/4 |

Cả 588 vùng điều khiển cần đo (21 mỗi ca có dự án) đều có
hình chữ nhật widget hiện tại hữu hạn, dương, hiện trọn và tâm nhận
được thao tác. Probe đối chiếu AccessKit với widget egui đăng ký thật
và vùng tương tác sau clip; chỉ nằm trong cửa sổ theo AT là chưa đủ.
Khoảng cách từ Search đến Dự án mới **32,28125–43,125 điểm logic**,
tuỳ ngôn ngữ. Tại 100%, chiều rộng Search là 438 điểm ở 900 và 930
điểm ở 1920. Nút hành động từng hàng và bảng bo góc hiện có đều vừa
ở các ca đã đo; chưa có bằng chứng cần thay bảng, pane hay điều hướng.

Thao tác con trỏ thật đã kiểm tra sắp theo Tiêu đề/Sửa lần cuối,
checkbox false→true→false và bỏ chọn, chọn thẻ Research, bỏ lọc thẻ
và quan sát lại cả ba hàng, gõ chuỗi không có kết quả, mở Dự án mới
rồi Hủy. Bốn phiên chưa lưu quay lại trình soạn thảo qua nút thật và
giữ nguyên nội dung, cờ chưa lưu, revision, byte nguồn. Không đổi
nguồn hay metadata các dự án khác; Resume chỉ cập nhật hợp lệ thời
điểm mở lần cuối và sửa thư mục của bản ghi đang hoạt động.
Một test Rust đạt trong 3,01 s, 463 test UI được lọc ra. Clippy nghiêm
ngặt all-targets của package đạt (14,55 s). Full gate và CI là bước riêng.

## Ảnh render thật

32/32 ảnh render thật (6,49 s, 463 test UI được lọc ra), kiểm tra đúng
kích thước vật lý, dùng `REQUIRE_SNAPSHOTS=1` và bỏ `UPDATE_SNAPSHOTS`.
Không đổi golden thường.

| Trạng thái | Cửa sổ logic, scale | Số ca EN/VI × sáng/tối |
|---|---|---:|
| Thư viện trống | 900×600, 100% | 4 |
| Có dự án | 900×600, 100/125/150%; 1920×1080, 100% | 16 |
| Tìm kiếm không kết quả | 900×600, 100% | 4 |
| Chọn thẻ Research | 900×600, 100% | 4 |
| Giữ phiên chưa lưu | 900×600, 100% | 4 |

Cả 564 vùng điều khiển được đo qua những ảnh này đều hiện trọn và
tâm nhận được thao tác. Không phải mọi nhãn đều đã đo phần chữ:
**ảnh trạng thái trống tiếng Anh cho thấy nút phụ Import project…
chỉ hiện “Import proje…”** dù vùng trung tâm còn rộng. R0 chưa đo
vùng/chữ hoặc kích hoạt riêng nút này; lỗi rút gọn chữ nhìn thấy là
mục nhỏ VUX-3a, không phải khẳng định Import không thể thao tác.
Cấp phát hàng nút theo chiều rộng cố định/lưu cache trong trạng thái
trống là nguyên nhân cần kiểm chứng. Giữ bố cục, bảng bo góc, màu
tím/lavender và hành động hiện có; đo chữ và khoảng cách CTA trong
PR UI riêng. Số đo trên không ủng hộ thay thiết kế lớn header/bảng.

[Manifest](VUX0B-DASHBOARD.manifest.json) ghi hash mã nguồn và patch,
28 số đo thực tế, hash 32 PNG và metadata, cùng hash ba log chạy.
Repo chỉ chứa hash/số đo synthetic; PNG/log gốc ở target private
đã ignore. Đường dẫn TempDir giả lập và chữ thời gian/caret thay
đổi mỗi lần; đối chiếu đúng tên ca, vùng và hình ảnh, không đòi
PNG giống byte giữa hai lần chạy.

## Cách chạy lại và giới hạn

Từ đúng harness đã chạy hoặc checkout tích hợp test tương đương,
dùng thư mục input/output mới và private:

```sh
umask 077
export TMPDIR="$(mktemp -d)"
export REQUIRE_SNAPSHOTS=1
unset UPDATE_SNAPSHOTS
cargo test -p pho-typeset-ui-egui --lib vux0b4_dashboard_geometry_and_interactions -- --nocapture --test-threads=1
cargo clippy -p pho-typeset-ui-egui --all-targets -- -D warnings
mkdir -p target
export VUX0B4_DASHBOARD_PICTURES="$(mktemp -d "$PWD/target/vux0b4-dashboard-pictures-XXXXXX")"
cargo test -p pho-typeset-ui-egui --lib vux0b4_dashboard_pictures -- --ignored --nocapture --test-threads=1
```

Registry tạm có ba dự án synthetic chỉ gồm nguồn (một lưu trữ)
và một bản ghi Trash ẩn. Không dùng thư viện/dự án của người dùng,
provider, build trust, compiler, chooser bên ngoài hay import.
Kiểm tra nguyên vẹn byte nguồn/registry trừ timestamp Resume,
không release/quit hay build worker, giữ revision phiên chưa lưu.
Không kiểm thử tiêu đề/thẻ dài, mọi trạng thái header/bảng,
mọi đường bàn phím, Windows/macOS, WM/IME hoặc thiết bị hỗ trợ
thực tế. Nghiệm thu native và thay đổi Dashboard tiếp theo là bước riêng.
