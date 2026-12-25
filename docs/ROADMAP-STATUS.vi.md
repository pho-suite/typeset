# PHO Typeset — chỉ mục trạng thái roadmap

[English](ROADMAP-STATUS.en.md) · [Kế hoạch UI](UI-PLAN.vi.md) · [Bảo mật](SECURITY.vi.md) · [Kế hoạch AI](AI-PLAN.vi.md) · [Roadmap giao diện](OVERLEAF-UX-ROADMAP.vi.md) · [Roadmap tính năng](OVERLEAF-FEATURE-ROADMAP.vi.md) · [Bảng M0](OVERLEAF-MENU-LEDGER.vi.md)

**Theo main đã rà soát:** `50a831a5076cac040ee41ad067fb4ee72afa617c` (24/12/2026,
PR22–59, gồm PR59 rồi PR58). Chỉ mục R0 tại một mốc, không phải tra PR trực tiếp, triển khai mới, nghiệm thu
release hay cấp quyền cho việc sau. Chi tiết nằm ở các kế hoạch liên kết; giữ log triển khai
lịch sử và mốc ảnh cũ.

## 1. Đã giao trên main

| Nhóm | Runtime/evidence đã merge | Giới hạn |
|---|---|---|
| Workspace và tìm kiếm | [#22](https://github.com/pho-suite/typeset/pull/22) thu gọn/focus/điều hướng PDF; [#23](https://github.com/pho-suite/typeset/pull/23) tìm project Unicode, hoa/thường/nguyên từ/bàn phím; [#24](https://github.com/pho-suite/typeset/pull/24) Code và Visual ngữ nghĩa | Đúng hai chế độ; chưa bảo đảm giao diện soạn thảo khớp trang PDF hay sửa được mọi bảng/hình/công thức. Find project literal, regex Replace đã có. |
| Review và History local | [#25](https://github.com/pho-suite/typeset/pull/25) reader/anchor có guard; [#26](https://github.com/pho-suite/typeset/pull/26) Accept/Reject/Undo; [#27](https://github.com/pho-suite/typeset/pull/27) backup/restore history có kiểm tra; [#28](https://github.com/pho-suite/typeset/pull/28) so sánh và lấy mẫu hiện tại | Cục bộ, chủ động; không history cloud chia sẻ. Giữ/xóa snapshot chi tiết hơn và nghiệm thu native là phần riêng. |
| Dashboard và registry | [#29](https://github.com/pho-suite/typeset/pull/29) tags/Recent/dòng gọn; [#47](https://github.com/pho-suite/typeset/pull/47) giải phóng lock đã lấy; [#50](https://github.com/pho-suite/typeset/pull/50) F05 Remove một/nhiều đúng tập đang hiện; [#55](https://github.com/pho-suite/typeset/pull/55) F04 chặn Trash project active **và tab đang mở không active**/alias | Chỉ metadata registry; không xóa source/recovery hoặc tự đóng rồi Trash. F05 all-or-none khác các lệnh cờ áp dụng tập con. Sửa lock không bảo đảm transaction toàn cục liên tiến trình. |
| References và feedback | [#33](https://github.com/pho-suite/typeset/pull/33) preview thư viện local, [#35](https://github.com/pho-suite/typeset/pull/35) chèn reference có guard chưa lưu; [#34](https://github.com/pho-suite/typeset/pull/34), [#36](https://github.com/pho-suite/typeset/pull/36)–[#37](https://github.com/pho-suite/typeset/pull/37), [#39](https://github.com/pho-suite/typeset/pull/39)–[#43](https://github.com/pho-suite/typeset/pull/43), [#45](https://github.com/pho-suite/typeset/pull/45)–[#46](https://github.com/pho-suite/typeset/pull/46) codec/store/plans/runtime/import/export feedback v2 giới hạn | [#31](https://github.com/pho-suite/typeset/pull/31) là thiết kế tài liệu, [#32](https://github.com/pho-suite/typeset/pull/32) chuẩn bị dependency đã khóa trước triển khai. Chuyển file góp ý thủ công, không cộng tác live. Tra cứu mạng hiện có vẫn chủ động, không xảy ra chỉ do điều hướng. |
| PDF và chrome native | [#38](https://github.com/pho-suite/typeset/pull/38) giữ vị trí đọc; [#44](https://github.com/pho-suite/typeset/pull/44) caption tích hợp/fallback native; [#51](https://github.com/pho-suite/typeset/pull/51) History Back cùng caption/gutter resize vô hình theo theme; [#52](https://github.com/pho-suite/typeset/pull/52) F07 worker giới hạn có guard generation/hủy; [#59](https://github.com/pho-suite/typeset/pull/59) F01 mẫu nguồn mới đầy đủ có kiểm, fail-closed khi bằng chứng thiếu/đổi/không đọc được/mơ hồ; PDF đã nhận vẫn hiện, export cũ xác nhận rõ | F01 PR59 gate cuối 927 đạt/0 lỗi/12 ignore, cả hai CI SUCCESS. Không attestation mọi input compiler/CAS: giữ giới hạn scan loại trừ/input động, policy chỉ metadata tệp lớn/binary, race scan và chi phí fingerprint luồng UI; nhánh filesystem không phân biệt hoa/thường dương tính native còn mở. Giữ giới hạn parser/bộ nhớ decode, WM/ACL native, ổ chậm và analyzer preflight riêng của F07. |
| An toàn nguồn phạm vi hẹp | [#56](https://github.com/pho-suite/typeset/pull/56) thao tác hàng giới hạn thân bảng đã kiểm; [#57](https://github.com/pho-suite/typeset/pull/57) completion Unicode range/suffix an toàn | Không phải parser TeX đầy đủ, bảo đảm mới về identity anchor dialog cũ hay đóng mọi vấn đề bảo mật. |
| Code đã có từ trước | F02 resume; ED-01 external-change/reload/merge có kiểm; workspace identity và live bibliography; F06 command registry một phần; Git local | Giữ giới hạn save/CAS và QA native còn mở; catalog F06 chưa chứng minh mọi đường menu đã dùng chung. Xem UI-PLAN §1.2, §10. |
| AI | A0 giải thích local, A1 request giải thích, A2 sửa vùng chọn, A5 sửa nhiều file đã chọn; [#58](https://github.com/pho-suite/typeset/pull/58) A2 kiểm span môi trường math literal hỗ trợ và thứ tự chính xác qua Preview request, Check và Apply, từ chối marker hỏng/mơ hồ/bị che và trộn verbatim không an toàn | Tắt mặc định; preview đúng nội dung + Send, phạm vi chọn có guard (A5 ≤8 file), duyệt từng edit/Undo, không tự lưu/build/tool. A2 vẫn là heuristic lexical trên đoạn chọn, không khai triển macro hay xác minh ngữ nghĩa; đoạn chọn trong math thiếu cả hai ranh giới và lệnh tham chiếu khác nằm ngoài phạm vi. |

**Cả năm sửa R2 ưu tiên đã duyệt đều đã merge:** F04 chặn Trash mọi project đang mở (#55),
ranh giới hàng bảng (#56), completion Unicode (#57), freshness PDF F01 (#59) và bảo vệ
math A2 (#58). PR58 là mục cuối, full gate trên head đúng đã review
`43c4466e4ae3a8722dd139b17ba8dfcbb440241f`: 937 đạt/0 lỗi/12 ignore (engine 372/372 đạt,
project 36 đạt/1 ignore, UI 421 đạt/9 ignore), cả hai CI SUCCESS và reviewer độc lập duyệt. Đây là các
kiểm soát theo phạm vi, không khẳng định đóng mọi lỗi bảo mật hay nghiệm thu release native.

## 2. Evidence/kế hoạch so với triển khai còn lại

| Mục | Trạng thái tại SHA đã rà |
|---|---|
| Nghiệm thu W01–W08 | [#30](https://github.com/pho-suite/typeset/pull/30) thêm test scale/locale tổng hợp và bảng bằng chứng headless; W05 nhiều trang render thật headless sau đó ở #38/#52. **Chưa nghiệm thu W01–W08 end-to-end native.** |
| Đo F03 | [#53](https://github.com/pho-suite/typeset/pull/53): hoàn thành chỉ đo, 20 mẫu/FS, 3.901 file đưa vào danh sách NTFS3 p95 open/refresh 37,345/6,566 ms, tmpfs 31,930/4,033 ms; thực tế 4.000 chấp nhận/4.001 ScanLimit. [Báo cáo đủ](F03-SCAN-BENCHMARK.vi.md). Không đổi cap/scan, không khẳng định I/O chậm/cold hay tốc độ luồng UI. |
| Hướng visual | [#48](https://github.com/pho-suite/typeset/pull/48) là **kế hoạch** visual. Owner chốt 24/12 19:54: style Overleaf, màu tím/lavender logo Typeset hiện có (không xanh lá). [VUX-0a #62](https://github.com/pho-suite/typeset/pull/62) merge `de12f7d` (24 compact + 32 raster tổng hợp), [bằng chứng](VUX0A-BASELINE.vi.md). [VUX-1 #63](https://github.com/pho-suite/typeset/pull/63) merge `2e51427`, owner duyệt [palette/style](VUX1-STYLE-EVIDENCE.vi.md). [VUX-0b1 #64](https://github.com/pho-suite/typeset/pull/64) merge `a1a5123`, full gate 950/0/14; [baseline 120 compact +48 raster](VUX0B-EDITOR.vi.md). Owner chốt lại 21:47–21:48: giữ pane bo góc, tách biệt; candidate phẳng trước không giao. [VUX-2a điều chỉnh #66](VUX2A-REFINED.vi.md) merge `af024ab`, chỉ nối hai nét rule sẵn: 32+2+24+120 ca thật, M1a4, 48 ảnh đối chiếu geometry chọn giữ nguyên, 22 test snapshot thường pass không tạo lại. [VUX-0b2a #68](VUX0B-TOOLBAR.vi.md) merge `d654d63`: 80 geometry/160 hủy popup, 20 edit/Undo, 32 PNG, 120 compact cũ. [PDF Find VUX-0b3b #69](VUX0B3B-PDF-FIND.vi.md) merge `cae9c2e`: 12/12 quan sát field clip, không nghiệm thu geometry. [Baseline toolbar PDF VUX-0b3 local](VUX0B3-PDF-TOOLBAR.vi.md) pass 28/28 control có kiểm, 36/36 raster trên source test PR67 đã ghi; không đổi runtime/golden, đo mật độ/focus popup và mismatch Export hủy nhưng guard stale thật giữ nguyên. Full gate/merge còn chờ. PR70 (`b54085b`) đã sửa Find compact; toolbar editor thích ứng đã merge PR71 (`ed282eb`). [Baseline sáu menu #72](VUX0B-ROOT-MENU.vi.md) merge `796d441`; [popup Heading/More #73](VUX2B2-POPUPS.vi.md) merge `3da2b6e`. PDF Zoom VUX-2c2, Dashboard, VUX-3–6 và QA native còn mở. |
| Hướng feature/menu | [#49](https://github.com/pho-suite/typeset/pull/49) roadmap và [#54](https://github.com/pho-suite/typeset/pull/54) **kiểm kê M0** đã có (22 ID palette ổn định, sáu menu chính), chưa đổi hay bỏ lệnh runtime. [M1a-1 #65](https://github.com/pho-suite/typeset/pull/65) đã merge tại `be68925` (full gate 954 pass/0 fail/14 ignored): [đường vào File tương đương (§9)](OVERLEAF-MENU-LEDGER.vi.md), strip recovery workspace, New file đích root tường minh, alias Compare/Reload file active và menu scroll bounded; giữ route và ID ổn định cũ. [M1a-2 #67](https://github.com/pho-suite/typeset/pull/67) merge `d2bfd1c`: [alias Dashboard Quit và thư viện Reference local có guard (§10)](OVERLEAF-MENU-LEDGER.vi.md); Sửa mở palette bằng chuột #74 merge `d1ede6f`; [M1b-1 File/Edit #75](M1B-FILE-EDIT.vi.md) merge `f78151e`. M1b-2, M2 và nghiệm thu route native còn mở. |

## 3. Chưa hoàn tất / quyết định riêng

- **QA release:** package clean thực trên Linux/X11 và Wayland được hỗ trợ, Windows, macOS;
  recovery/autosave qua crash thật; IME tiếng Việt, Orca/NVDA/VoiceOver, caption kéo/resize/
  snap/dirty close thật, menu hẹp, HiDPI/nhiều màn hình và quyền mở/xuất PDF native.
  Kiểm/duyệt native không thể thay bằng test headless. UI-PLAN QA-01/02 là gate release P0;
  QA-03 là P1.
- **Bảo mật còn mở:** xem SECURITY §5 đúng SHA: chính sách containment/path/config project
  chung, xóa file dirty/giữ snapshot/trùng recovery, rollback setup, dừng build/publication
  retex, audit/trust/TOCTOU MCP, focus Cancel của dialog confirm, i18n, và giới hạn A2 về lệnh
  tham chiếu, khai triển macro, ngữ cảnh vùng chọn còn lại. Không suy ra đã đóng từ các sửa R2
  theo phạm vi hay F05/F07; F07 native/I/O chậm, lịch analyzer preflight và CAS đích
  là giới hạn riêng.
- **Tính năng đề xuất:** FP2 Find regex giới hạn, FP3a Copy an toàn, FP3b dọn cache sinh ra
  rồi biên dịch, FP4 Visual có cấu trúc phong phú hơn, FP5/6 đường vào local/AI mới và A3/A4
  tùy chọn, FP7 viewer native phụ và export format phong phú. Literal search, source ZIP,
  Presenter, export PDF, references, Git local và AI đã có thật; các phần mở rộng chưa có.
  Không triển khai account, cộng tác từ xa, cloud storage chia sẻ, billing, đổi GPU/parser/
  backend hay tự gửi trong kế hoạch này.

## 4. Các PR tiếp theo nên làm

1. **VUX-0 (R0 bằng chứng):** chốt đúng main, đối chiếu bảng M0 cũ với F05 #50/F04 #55
   metadata, gate PDF đã nhận/còn mới của F07 #52 và F01 #59, History #51 và guard A2 #58
   đã merge. Giữ predicate lịch sử ở SHA đã kiểm kê. Chụp fixture tổng hợp
   tương đương dashboard đầy/rỗng, Code/Visual split/overflow, search, Review, History, settings,
   compile/log/PDF; EN/VI sáng/tối 900×600, 1024×768, 1366×768, 1920×1080 logic,
   compact 100/125/150%. Ghi geometry component, contrast role thực, bàn phím/AT và nguồn gốc
   fixture/raster ổn định; không commit ảnh tham chiếu riêng, nội dung dự án/tài khoản hay asset
   sao chép. Chụp native chỉ khi có quyền riêng, không đồng nghĩa nghiệm thu native.
2. **VUX-1 (R1 chỉ style):** palette ngữ nghĩa và button riêng Typeset, tím/lavender/neutral từ logo,
   Compile/Stop split, outline/ghost/selected/hover/focus/disabled; dùng kit/token có sẵn và
   màu từ logo trong roadmap visual, giữ màu warning/error/diff ngữ nghĩa, tùy chọn dark/PDF paper.
   Kiểm contrast tổng hợp text bật ≥4,5:1, focus/control ≥3:1, separator hiện có ≥1,15,
   vùng bấm AccessKit dương, cả hai theme và mọi trạng thái fixture. Owner review ảnh trước/sau
   tương đương về style trước VUX-2; không thêm schema preference hay dependency dùng chung.
3. **VUX-2 (R1 chrome/mật độ):** rail/file/outline/tab, toolbar editor/PDF theo chiều rộng
   và overflow xác định, hiện đủ lệnh hữu ích lúc rộng, control có tên tới được lúc hẹp.
   Giữ gap 4 pt giữa pane trừ khi duyệt riêng, hàng caption/gutter History, fallback native,
   vùng kéo/bấm, close có guard, Code|Visual và build/freshness. Test không đổi source khi
   điều hướng, focus và resize; so p50/p95 idle/gõ/resize không suy số headless sang native.
4. **M1a (R1 ưu tiên đường vào):** có thể sau khi đối chiếu M0, song song với visual trong PR
   tách biệt; chỉ thêm **alias** qua đúng handler/predicate có kiểm, chưa bỏ lệnh cũ tới khi
   đường thay thế pass chuột/bàn phím/AT. Recovery dễ thấy cả khi chưa có tài liệu, File active
   khác đích folder/row chọn rõ, References có tên toàn cục kể cả Typst/thư viện không cần
   project nơi hỗ trợ, Vim/retex transient khác Settings draft/Save, giữ trust/guard
   Review/AI/PDF/export. M1b gom menu sau M1a đã test, M2 kiểm lại ma trận đường vào + bàn phím/
   AT/compact (style VUX-4), không triển khai style hai lần. Tiếp VUX-3/4/5 và nghiệm thu VUX-6
   theo roadmap gốc; không giấu chức năng mới trong điều hướng.

**Ranh giới review/phê duyệt:** từng phần PR riêng, reviewer độc lập, đúng base/head, risk,
bằng chứng/giới hạn, gate không đổi `REQUIRE_SNAPSHOTS=1 ./scripts/security-check.sh`, cả hai
CI xanh và không còn P1/P2 trước merge. Không tự review hay hạ gate; ghi rõ QA release native.
R1 ở đây chỉ điều hướng/style, không đổi ngữ nghĩa bảo mật. Thay đổi persistence/ghi source/
registry/mạng/phạm vi AI cần R2 duyệt riêng, threat-check/test âm/review độc lập; đổi quyền/xác
nhận build, dependency/rev/CI/chính sách release, backend/viewer native phụ hay dịch vụ cloud
là R3 riêng do người có thẩm quyền duyệt (xem [SDLC an toàn](SECURE-SDLC.vi.md)).
Duyệt các sửa R2 phạm vi hẹp đã qua không cấp quyền làm tính năng tương lai.
