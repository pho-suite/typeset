# R2 — phân biệt xung đột dirty external thật với edit local

[English](R2-EXTERNAL-WARNING.en.md) · [UI plan](UI-PLAN.vi.md) · [Security](SECURITY.vi.md) · [Search R0 lịch sử](VUX4-SEARCH-R0.vi.md)

**25/12/2026 — phạm vi R2 đã duyệt, focused checks thật qua; gate tích hợp, review độc lập và duyệt/merge maintainer còn chờ.** Main đối chiếu `2a415abd5fff44ededacefd20c9f80f85e79d425`; harness regression-first `8ed62fbf27ecebb4948d02b23f663e7c4622070a`; candidate đã chạy chính xác `ec3cfe5c0b0bbf8e6f2478569362a371671cda49`, tree `07b19fc64bb7195522c3786ff6467a670f496e13`. Không đổi dependency, build trust, định dạng lưu, runtime Search, route Save/recovery/merge hay golden.

## Nguyên nhân và sửa hẹp

VUX4 Search R0 synthetic lịch sử phát hiện toast lỗi dirty-file che đuôi kết quả ở 8/8 tương tác thật dù byte disk không đổi. Engine `file.external_status` so buffer hiện tại với disk đọc được để trả field công khai `changed`. Edit chưa lưu thường vì thế có changed; UI coi là xung đột bên ngoài và có thể dùng mất identity thông báo trước khi xảy ra xung đột thật về sau.

Giữ nguyên `changed`; thêm bool tường minh `dirty_conflict` tính trên **cùng** mẫu disk đọc được đã kiểm: dirty và disk khác cả `original` lẫn text hiện tại. Không đọc disk thêm. Chỉ nhánh UI dirty-and-changed hiện có bỏ cảnh báo và xóa dedup khi row có đủ năm flag bool: dirty=true, changed=true, deleted=false, unreadable=false, dirty_conflict=false. Flag thiếu, null, chuỗi, số, container hoặc mâu thuẫn giữ hành vi nhánh cũ. Xử lý xóa dirty vẫn trước; disk về baseline hoặc cùng byte buffer xóa identity thông báo nhưng không tự coi đã Save hay đổi trạng thái tài liệu.

| Disk đọc được đối với buffer dirty | Legacy changed | New dirty_conflict | Route UI hiện có |
|---|---:|---:|---|
| Bằng original, khác buffer chưa lưu | true | false | Không cảnh báo external |
| Khác cả original và buffer chưa lưu | true | true | Cảnh báo external thật một lần, không ghi đè |
| Bằng buffer chưa lưu dù khác original | false | false | Không cảnh báo xung đột; vẫn dirty tới Save chủ động |

Với tab sạch `changed` vẫn điều khiển route reload sạch có kiểm cũ. Status lỗi/thiếu không xóa dedup đang có. Path thiếu/không phải file giữ phân loại deleted cũ (gồm thư mục, FIFO, link gãy); nếu path là file nhưng lỗi canonical/đọc/UTF-8/kích thước, giữ unreadable. Conflict=false hay unreadable không chứng minh được quyền ghi an toàn. So sánh original/current và CAS khi Save, xử lý conflict chủ động, recovery và baseline three-way merge không đổi.

## Tiêu chí nghiệm thu và kiểm tra thật

- **RED:** harness chỉ test chính xác, ba engine test lỗi vì chưa có field bool mới (legacy changed vẫn true khi edit chỉ trong bộ nhớ); poll UI production thật lỗi đúng vì cảnh báo sai sau khi kiểm source/revision không đổi. Exit 101, qua 0/4.
- **GREEN:** engine 3/3 + UI 2/2 focused qua. Poll edit dirty-memory thật không toast/dedup; reload tab sạch ẩn tăng revision, divergence thật về sau báo một lần, disk về baseline rồi divergence báo lại, convergence xóa dedup nhưng giữ dirty. Toast vẽ thật và thông báo AccessKit synthetic đều quan sát được qua editor frame ổn định; status command không khả dụng giữ identity thông báo thật. Nhánh xóa hiện có cảnh báo. Test UTF-8 hỏng, quá lớn, thư mục, FIFO Linux, link gãy và symlink ra ngoài Unix giữ buffer, original, dirty, revision và byte disk/sentinel tương ứng; không đọc special file/ghi source thêm.
- Khôi phục recovery và merge apply giữ baseline original đúng; disk divergent về sau vẫn bị Save chủ động thật từ chối, reload sạch/Save cập nhật baseline chỉ qua route hiện có. 12/12 safety cũ (reload sạch, conflict dirty thật, stale conflict, merge, crash drafts và Save kiểm byte) qua.
- Engine Search cũ 3/3 + UI 1/1 qua. VUX4 Search thật hiện tại 3/3 qua, 1 raster ignored tường minh (27,47 giây); 28 geometry + 8 ca full controls + 2 disabled và 16/16 ca R1 pointer focus theo Code backend/locale/theme/viewport. Fixture disk không đổi dirty nay **0/8** toast che đuôi; 8/8 ca click cùng/khác file và 16/16 ca R1 đồng bộ focus đúng, guard source/disk/PDF giữ nguyên. Không sửa manifest/capture lịch sử R0/R1; không chạy GPU/raster mới.
- Clippy strict workspace all-target qua (19,54 giây). Inventory chính xác: engine 375, UI 494. Tổng các focused/filter cũ: 24 qua, 0 lỗi, 1 raster ignored tường minh. Không khẳng định nghiệm thu WM/IME/screen-reader native, filesystem đa OS hoặc package.

Các lượt chẩn đoán UI harness trung gian gặp quan sát AT frame sizing đầu và yêu cầu xử lý texture delta non-raster; kiểm paint/AT nhiều frame thật cuối qua, không đổi route thông báo.

## Threat-check bốn câu hỏi

1. **Input:** byte source, baseline đã lưu, nội dung dirty hiện tại, mẫu/path disk và flag status là dữ liệu không tin cậy. Text chỉ chỉnh trong bộ nhớ không được che cảnh báo edit external thật về sau.
2. **Ranh giới:** dùng kiểm file, canonical path khớp chính xác, đọc UTF-8 giới hạn 8 MiB và cùng mẫu hiện có. Không đọc thêm, source ngoài, command/dependency/quyền hoặc mạng. Giữ guard unreadable, missing/non-file và reload sạch cũ; không khẳng định TOCTOU/atomicity mới. Status mơ hồ/hỏng không cho phép bỏ cảnh báo dirty-change cũ.
3. **Dữ liệu:** status chỉ đọc; nhánh UI dirty chỉ đổi toast/dedup. Poll dirty không đổi original, byte source, revision, dirty; status lỗi/chưa biết không cấp quyền Save. Reload sạch và xóa dirty vẫn route có kiểm cũ. Giải quyết conflict vẫn cần original/current/snapshot chủ động và CAS hiện có.
4. **Test:** red tái hiện; typed-flag compatibility thật, engine baseline/recovery/merge, Save stale, test âm bounded read/path, editor poll/paint/AT synthetic dedup thật, safety/Search cũ và R0/R1 thật. Native và gate tích hợp đầy đủ tách riêng.

## Truy vết, tái hiện và rollback

Hash xác nhận log riêng chính xác, không chứa file người dùng hoặc đường dẫn bí mật trong tài liệu; chỉ dùng fixture synthetic. SHA harness red và runtime/test green ghi trên. Hash log chẩn đoán trung gian: focused `7b3926d` `977f5e4fe03218b27d2bdc47ac86a007394034170cc45f3a09db2dc1088c21ec` (4.062 byte, AT frame sizing); focused `36dc8d3` `968eeaafc94efaf77bebf0312bb34159b13f7b7ecb293b3d78da01c3ef59dfc9` (3.852 byte, guard texture disposal). Không coi các lượt này là pass cuối.

| Lượt chạy | SHA-256 | Byte |
|---|---|---:|
| Regression-first RED (8ed62fb) | `d6f370b0d8e5a532d9d7b17fdfb49f6dfcbf5769df7767d393a87955c41a3bcf` | 6,115 |
| Focused GREEN (ec3cfe5) | `a7d3aac520d09d40c4d433aaa082aeea52fe6e379814c1020b97521cb39fd739` | 3,268 |
| Safety cũ | `8502e63ca3058449fc0bbbddedc10beb2756e0be684e415bf7bb2f0c04c7aee4` | 33,038 |
| Search cũ | `73b3c20f5c51bfa0ecbe3d9441932bdbabde19a0e603df225ed66867d1977a11` | 2,929 |
| Search R0/R1 thật | `60ef1de1ae55b89f95c87693949c02079953376e9d037240959ce5e831b20b06` | 548,144 |
| Clippy strict | `dd82bf7e6296d7027dada7f74600e43a7672fcaa168c9362c1da68f117d5c63a` | 1,669 |
| Inventory | `56390eb92a93ef7407708e14e7d016cfea843f0f13e77a6ff7baeb1b6321c579` | 80,125 |

Dùng thư mục tạm riêng, `REQUIRE_SNAPSHOTS=1`, không `UPDATE_SNAPSHOTS`, workspace offline tuần tự:

```sh
cargo test --workspace --lib --locked --offline -j1 r2_external_warning -- --test-threads=1 --nocapture
cargo test --workspace --lib --locked --offline -j1 project_search -- --test-threads=1 --nocapture
cargo test --workspace --lib --locked --offline -j1 vux4_search -- --test-threads=1 --nocapture
cargo clippy --workspace --all-targets --locked --offline -j1 -- -D warnings
```

Rollback là revert một thay đổi R2 hẹp (producer, consumer, test/docs liên quan). Field thêm không có schema dữ liệu lưu hoặc migrate; revert trả hành vi cảnh báo cũ, không cấp quyền ghi source mới. Fallback thiếu field cũ vẫn thận trọng khi tích hợp. Vẫn cần gate tích hợp hoàn chỉnh, review riêng và duyệt/merge maintainer theo Secure SDLC.
