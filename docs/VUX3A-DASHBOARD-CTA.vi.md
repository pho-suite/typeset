# VUX-3a — Chỉnh CTA Dashboard trống

[English](VUX3A-DASHBOARD-CTA.en.md) · [Manifest](VUX3A-DASHBOARD-CTA.manifest.json) ·
[Baseline Dashboard R0](VUX0B-DASHBOARD.vi.md)

**25/12/2026 — bằng chứng kiểm thử thật, còn gate tích hợp/CI.**
Ảnh trạng thái Dashboard trống tiếng Anh ở R0 hiện “Import proje…”
dù canvas còn rộng. Hai nút hiện có dùng cấp phát hàng 200 điểm
được lưu cache, nên chiều rộng đã bị giới hạn không thể đo lại để
đủ chữ. VUX-3a đo trước hai mặt nút Craft thường và khoảng cách
hiện có rồi đặt hàng giữa; khi từng nút vừa nhưng cả hàng không
vừa thì xếp dọc, giữ nguyên thứ tự hành động. Đường chỉ có một nút
giữ như cũ. Không thêm hành động, handler, token, đường metadata
hay dependency; không đổi header, bảng/pane bo góc, điều hướng,
màu hoặc vòng đời dự án.

## Kết quả tập trung thật

Candidate chạy chính xác `0de207f6bceb07a055d2787116afccd99f710133`,
trên candidate tích hợp R0 `75f222b7a9ff6036421b013ce14ec14e03020c60`.
Manifest/bằng chứng R0 cũ giữ nguyên.

- **24/24** ca shell thật: 900×600 và 1920×1080 logic, 100/125/150%,
  EN/VI, sáng/tối. Cả hai nhãn CTA trống đều vẽ đầy đủ, vùng glyph thật
  nằm trong nút và vùng clip. Hàng vẫn căn giữa (lệch ≤3 điểm logic),
  hai nút không đè lên nhau. Import EN rộng 102,5 điểm, glyph đủ
  khoảng 85 điểm (100%); Import VI rộng khoảng 88,8 điểm. Khoảng cách
  giữa nút vẫn 8 điểm.
- **24/24** Focus AccessKit vào Import, xác minh đúng focus Craft
  thật; Shift+Tab/Tab/Shift+Tab qua hai CTA trống, Enter mở dialog
  Dự án mới hiện có và con trỏ Hủy đóng lại. **Không kích hoạt
  Import**, không chooser thực tế hay nhập file.
- **2/2** ca component synthetic hẹp (EN/VI), chọn chiều rộng canvas
  trên chiều rộng từng nút nhưng dưới tổng hàng: cả hai nhãn vẫn vẽ
  đầy đủ khi xếp dọc, sau đó trở lại hàng ngang khi mở rộng, không kích
  hoạt bất kỳ hành động nào. Đây là ca component, không phải kích
  thước cửa sổ native ngoài phạm vi hỗ trợ.
- Regression Dashboard R0: **28/28** số đo có dự án giống hệt
  (588 vùng điều khiển), **8/8** thao tác con trỏ chọn/sắp/lọc/tìm/
  Dự án mới-Hủy và **4/4** Resume phiên chưa lưu. Bảo toàn
  registry/nguồn/phiên, trừ timestamp bản ghi đang mở được
  cập nhật hợp lệ khi Resume.
- Hai test Rust mới đạt (4,14 s), test geometry R0 đạt (3,17 s),
  inventory UI 469; Clippy workspace nghiêm ngặt đạt (22,44 s).

## Đối chiếu ảnh cùng ca

32/32 ảnh render thật sau sửa có ID ca và kích thước vật lý đúng
R0 (6,58 s). **28 geometry không trống giống hệt**; bốn bản ghi
trống chỉ khác vị trí nút Dự án mới trong vùng trống. So sánh pixel
thực tế giữa trước và sau:

| Nhóm ảnh | Số cặp | Khác biệt thật |
|---|---:|---|
| RGBA giống hệt | 20 | Không đổi pixel |
| Nhiễu dưới ngưỡng | 4 | Tổng 7 pixel, delta kênh tối đa 1 |
| CTA trống | 4 | Chỉ EN x453–660, y299–322; VI x465–649, y299–322 |
| Có dự án, rộng | 4 | Chỉ glyph đường dẫn synthetic thay đổi, geometry giữ nguyên |

Ở bốn cặp trống, pixel có delta kênh >40: EN tối 1131 / sáng
1101; VI tối 811 / sáng 765. Mọi pixel khác biệt nằm trong hàng
CTA nói trên. Ảnh trống EN đã hiện đầy đủ **“Import project…”**.
Bốn ảnh bảng rộng chỉ khác chữ đường dẫn TempDir synthetic:
x930–1282 tại dải chữ hàng y240–252, 292–304, 344–356; không đổi
UI bố cục. Bộ so sánh renderer thông thường dùng ngưỡng delta
tuyệt đối kênh >40. Đây là đối chiếu đúng ca, không khẳng định
pixel chữ đường dẫn động giống hệt.

Filter snapshot thường **22/22** đạt (11 engine, 11 UI), đặt
`REQUIRE_SNAPSHOTS=1`, bỏ `UPDATE_SNAPSHOTS`. Không đổi golden,
không thêm ảnh reference.

[Manifest](VUX3A-DASHBOARD-CTA.manifest.json) lưu ID ca, hash ảnh
trước/sau và metadata, vùng/số pixel thay đổi thực tế, vùng chữ
tập trung cùng hash log. Ảnh/log raw vẫn ở target private bỏ qua
bởi Git. Hash manifest R0 giữ nguyên.

Chạy lại từ candidate đã ghi hoặc tích hợp tương đương, với
`TMPDIR` private mới và [quy trình chụp R0](VUX0B-DASHBOARD.vi.md):

```sh
cargo test --workspace vux3a_dashboard_cta -- --nocapture --test-threads=1
cargo test --workspace vux0b4_dashboard_geometry_and_interactions -- --nocapture --test-threads=1
cargo clippy --workspace --all-targets -- -D warnings
# Với VUX0B4_DASHBOARD_PICTURES private mới và REQUIRE_SNAPSHOTS=1:
cargo test --workspace vux0b4_dashboard_pictures -- --ignored --nocapture --test-threads=1
cargo test --workspace snapshot -- --nocapture --test-threads=1
```

Chỉ chỉnh việc chữ bị rút gọn đã đo, không phải redesign hoặc
nghiệm thu native. Không dùng dự án thật/import/mạng/compiler,
không kiểm thử WM, native accessibility hay IME thật. Review,
gate/CI tích hợp và các cải thiện Dashboard khác là bước riêng.
