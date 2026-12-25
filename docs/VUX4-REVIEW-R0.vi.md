# VUX-4 — Baseline Review sidebar R0

[English](VUX4-REVIEW-R0.en.md) · [Manifest](VUX4-REVIEW-R0.manifest.json) ·
[Roadmap giao diện](OVERLEAF-UX-ROADMAP.vi.md)

**25/12/2026 — baseline kiểm thử thật, chưa nghiệm thu native.**
Main đã rà `bc7ec55fd465d6fea681c3c4f3425e0be4f24b99` (PR81),
harness chạy chính xác `1761c26380868378d32532f7addd25e6e141c76a`.
Kiểm thử Review sidebar hiện có trong Code LineEditor/split workspace
thật với tiêu đề tích hợp giả lập và PDF một trang tự tạo.
Không đổi runtime, bố cục/style, dependency, định dạng Review, ghi
nguồn hay mạng. Giữ pane Typeset bo góc, tách biệt và màu logo theo
mong muốn của chủ dự án.

## Số đo và phần chữ vẽ thật

| Nhóm | Ma trận | Số ca |
|---|---|---:|
| Chọn review legacy, cửa sổ gọn | 900×600, 1024×768 × EN/VI × sáng/tối × 100/125/150% | 24 |
| Chọn review legacy, cửa sổ rộng | 1920×1080 × EN/VI × sáng/tối × 100% | 4 |
| Thao tác hiện có | 900×600 và 1920×1080, EN/VI, sáng/tối, 100%; mỗi ca legacy và versioned | 8+8 |

Cả **280/280** vùng điều khiển chính ở 28 cấu hình đều được đăng ký,
hiện trọn, có hiệu lực và tâm nhận được thao tác. Khoảng Manage–Refresh
thật là 8 điểm logic; cả 28 ca vẽ đủ chữ Quản lý bình luận, Đi tới bình
luận, Chấp nhận/Bỏ đề xuất, không chỉ nhãn AT. Scope/status, rail/Ẩn
pane và hàng chọn cũng vừa. Probe đối chiếu widget đăng ký ở pass hiện
tại, biến đổi tọa độ toàn cục và vùng tương tác sau clip với ID AccessKit
thật. Không coi vùng chưa xác định là clipping; trước click con trỏ
còn yêu cầu response thật báo hover, không chỉ số đo.

Trong 140 hàng đã quan sát, 128 hiện trọn, 12 bị clip ở hàng cuối của
danh sách có giới hạn (các ca 900×600), nhưng tâm cả 140 hàng đều
nhận được thao tác. Chữ hàng chọn chủ động rút gọn ở 12/28 ca gọn:
nhãn hỗ trợ vẫn đầy đủ, đường tooltip hiện có giữ nguyên; chưa đo
phần vẽ tooltip hoặc nghiệm thu thiết bị hỗ trợ thực tế. Nhãn Đoạn
trích và Khác biệt vẽ đầy đủ ở 28/28, Trả lời vẽ đầy đủ ban đầu
16/28. **4/4 ca gọn 100%** cuộn wheel thật trong phần Review detail
đến Trả lời rồi cuộn trở lại nút Chấp nhận; bốn ca rộng đã hiện
Trả lời. Đây là viewport cuộn hoạt động, không khẳng định mọi dòng
detail đồng thời vừa mà không cuộn hoặc đã thử wheel ở mọi scale.

## Đường thao tác và guard local thật

Cả tám cấu hình ngôn ngữ/theme/kích thước chạy độc lập hai định
dạng trên dữ liệu synthetic tạm:

- Mở bộ lọc bằng con trỏ thật; chọn option bằng AccessKit thật
  (geometry widget chưa xác định, không tính là click con trỏ).
  Tệp này/Toàn dự án và Tất cả/Chưa xử lý/Đã xử lý cho đúng
  danh sách. Đảo thứ tự danh sách legacy tạm rồi Refresh thật
  vẫn giữ đúng định danh đang chọn.
- Hai định danh legacy trùng có ID node hàng riêng nhưng detail
  mơ hồ không cho Đi tới và không có nút Chấp nhận. Neo
  `../outside.tex` vô hiệu Đi tới/Chấp nhận; thử kích hoạt AT
  vẫn không sửa, điều hướng hay ghi metadata. File synthetic ngoài
  dự án còn nguyên byte.
- Jump Unicode legacy: Option+Space kèm ký tự khoảng trắng không
  ngắt là bất hoạt ở host hiện tại (guard có sẵn), rồi Enter đúng
  focus đi tới đúng vị trí ký tự trong file khác, không chèn chữ.
  Versioned dùng con trỏ thật Đi tới đúng neo ký tự đã kiểm tra.
- Cả hai dùng click con trỏ ở response hover thật để Chấp nhận →
  buffer dirty/pending → Hoàn tác và Bỏ đề xuất. Chấp nhận không
  ghi nguồn, Hoàn tác khôi phục buffer và nguyên bản ghi đề xuất,
  Bỏ chỉ đổi metadata local decision/resolved dự kiến. Fixture
  versioned dùng chọn Shift+Right thật trong LineEditor và luồng
  Manage→Upgrade→Re-anchor→Confirm local đã có, **chỉ để chuẩn bị
  fixture tạm**. Byte backup legacy gốc giữ nguyên; đối chiếu cả
  bản ghi versioned ngoại trừ trường Reject dự kiến.
- Thao tác xem/lọc/guard vô hiệu/cuộn/refresh giữ nguyên nội dung,
  cờ dirty, revision, byte metadata theo dự kiến; đối chiếu đệ quy
  đường dẫn, kiểu mục và mọi byte cây nguồn/PDF. Không compiler,
  provider, chooser xuất/nhập, publication, dữ liệu thật hay ghi
  nguồn. Recovery/registry test ở thư mục tạm private.

Một test Rust tập trung đạt (20,51 s; lọc 483 test UI). Clippy
nghiêm ngặt workspace đạt (14,37 s).

## Render thật

32/32 ảnh render thật đúng kích thước vật lý (14,95 s, lọc 483
test UI), `REQUIRE_SNAPSHOTS=1`, bỏ `UPDATE_SNAPSHOTS`. Không đổi golden.

| Trạng thái | Geometry | Số ca |
|---|---|---:|
| Legacy không có bình luận | 900×600 @100 | 4 |
| Legacy neo/đề xuất/trả lời chính xác | 900×600 @100/125/150, 1920×1080 @100 | 16 |
| Legacy neo không an toàn/không truy cập | 900×600 @100 | 4 |
| Versioned bản ghi local đã kiểm tra | 900×600 @100 | 4 |
| Versioned dirty pending / Hoàn tác | 900×600 @100 | 4 |

Cả 308 vùng điều khiển chính trong ảnh đều đăng ký và hiện trọn:
296 hiệu lực có tâm nhận thao tác, 12 vô hiệu đúng ở trạng thái
unsafe/pending. 108 hàng có tâm nhận thao tác (92 hiện trọn,
16 clip trong danh sách). Bốn ảnh versioned pending giữ nhãn
Hoàn tác, Mở lại đề xuất, Đánh dấu chấp nhận hiện rõ. Không xem
việc vẽ nút vô hiệu là quyền kích hoạt.

[Manifest](VUX4-REVIEW-R0.manifest.json) lưu hash nguồn/test chính
xác, 28 geometry và 16 thao tác theo định dạng, hash PNG/metadata,
32 file góp ý fixture private, tám hash backup legacy giống nhau
và file nguồn/PDF synthetic chung. PNG, fixture, log raw giữ
trong target private đã ignore. ID versioned thay đổi giữa lần
chạy; đối chiếu ID ca và vùng ảnh thay vì đòi byte ảnh tên động
giống hệt.

## Quyết định / giới hạn

**Giữ bố cục Review hiện có.** Các nút chính vừa ở cửa sổ gọn/rộng;
clip danh sách/detail ban đầu đã có cơ chế cuộn hoạt động. Chưa
có lỗi core đã đo đủ để đổi thiết kế R1 theo suy đoán. Giữ pane
bo góc tách biệt, scope/status local, guard quyết định, màu ngữ
nghĩa và nhãn hỗ trợ đầy đủ. Nhãn Close của dialog host Manage
trong bước chuẩn bị VI vẫn là tiếng Anh (bốn quan sát tập trung),
geometry widget chưa xác định. Ghi nhận riêng về localization,
không khẳng định sidebar clip hay đổi hành vi host dùng chung.

Chạy lại từ candidate ghi trên, với input/output tạm private mới
và không cập nhật snapshot:

```sh
umask 077
export TMPDIR="$(mktemp -d)"
export REQUIRE_SNAPSHOTS=1
unset UPDATE_SNAPSHOTS
cargo test --workspace vux4_review_r0_geometry_and_routes -- --nocapture --test-threads=1
cargo clippy --workspace --all-targets -- -D warnings
mkdir -p target
export VUX4_REVIEW_PICTURES="$(mktemp -d "$PWD/target/vux4-review-pictures-XXXXXX")"
cargo test --workspace vux4_review_r0_pictures -- --ignored --nocapture --test-threads=1
```

Giữ nguồn gốc bằng chứng trước sửa theo SHA đã chạy. Review cuối,
gate/CI tích hợp là bước riêng. Chưa kiểm thử nội dung dài hơn,
thư viện thật, chooser/IME/AT native, hệ điều hành/quản lý cửa sổ
thực tế. Thay đổi nghiệp vụ Review, persistence, định dạng
portable, chia sẻ/mạng cần phạm vi riêng.
