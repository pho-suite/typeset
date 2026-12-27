# PHO Typeset — chỉ mục trạng thái roadmap

[English](ROADMAP-STATUS.en.md) · [Kế hoạch UI](UI-PLAN.vi.md) · [Bảo mật](SECURITY.vi.md) · [Kế hoạch AI](AI-PLAN.vi.md) · [Roadmap giao diện](OVERLEAF-UX-ROADMAP.vi.md) · [Roadmap tính năng](OVERLEAF-FEATURE-ROADMAP.vi.md) · [Bảng M0](OVERLEAF-MENU-LEDGER.vi.md)

## Kiểm kê nghiệm thu hiện tại (27/12/2026)

Main sản phẩm đã rà `48f58bca2685a868be95f7cc35268fcd7bd6ce95` (tree `c093b0abf8b442bbf11a67a50eb69f2d6c2ebc56`); PR #81–127 bên dưới đã merge, không phải đề xuất. Head PR127 được review đúng `456394044d79780a334ffd90ca3a7a83fc3469b9` có tree đồng nhất: full gate local 1.353 test Rust thường + 2 test con F01 đạt, 0 lỗi, 41 ignore; fmt/strict/MSRV/deny và cả hai job CI chính thức đạt. Gate tập trung riêng 18 Rust + 47 Python thuần (65), gồm biên dịch no-run; không phải native hoặc thực thi FAC0. Gate/log trước đó giữ nguyên là bằng chứng lịch sử.

| Phạm vi | Quyết định hiện tại và giới hạn |
|---|---|
| UI/UX | Đã giao đường vào/evidence synthetic VUX4–6/M2/Word Count/Layout/About. Giữ tím theo logo/lavender, pane bo góc tách biệt và **Code / Visual**. Không khẳng định WYSIWYG mọi trang, giống Overleaf tuyệt đối hay nghiệm thu native. |
| Tính năng | FP2 regex Find, FP3a Copy source đã lưu, FP3b giữ staging/biên dịch sạch; FP4 bảng/caption/hình/công thức đơn giản có kiểm và Undo (không hỗ trợ → Code); FP5 nhãn rõ, FP6 Preview Send đúng consent và A5 Apply/Undo đã review, FP7a Presenter fullscreen. Không thêm mạng tự động, cây TeX sửa tự do hay cloud. |
| Xuất | #111 bỏ Markdown/HTML/DOCX khỏi roadmap, **không phải hoãn**. Giữ PDF, ZIP source và Presenter; #125 cho ZIP mới trong project, từ chối điểm đến trong project đã tồn tại; ngoài project không đổi. Viewer native phụ tùy chọn vẫn R3 riêng. |
| Fast Auto Compile | FAC1 publication đúng request, Save/retire thao tác source và danh tính artifact/SyncTeX đã nhận tới #124/#125; FAC2 ưu tiên render trang thấy và giữ texture đúng scale cùng generation #116/#123. Không attestation nguyên tử toàn compiler hay cache xuyên generation; chưa đo tốc độ. |
| FAC0 | #101 smoke lịch sử 3 trang, #119 giao thức matrix, #126/#127 snapshot đã kiểm và handoff capture đồng bộ/parser/supervisor thuần. Pilot capture mới thực tế, oracle đủ sáu kiểm tra, đếm trang 100/200/300, 20 quan sát pha đạt/cell (tổng 60 cặp lạnh/ấm), p50/p95/CPU/RSS/disk/hiển thị native **NOT_RUN**. Chưa chứng minh được kênh thực thi công cụ/namespace đáng tin trong sandbox hiện tại. Checkpoint verifier metadata thuần 54/54 synthetic là riêng tư, chưa merge, không cấp quyền. Guard owner UID0 nghiêm ngặt hiện có không đổi. |
| FAC3–5 | FAC3 R0 #118 có phản ví dụ logic, chưa chứng minh tương đương clean cùng engine thực. Giữ biên dịch ngoài sạch cả tài liệu; không cache incremental runtime. Đánh giá Typst/retex chạy lâu dài (FAC4) và preview trang tạm tùy chọn (FAC5) có điều kiện, chưa giao và không cam kết biên dịch chỉ trang hay output đầy đủ. |
| Native release | Gói Linux candidate đã qua kiểm tra tĩnh (chi tiết bên dưới); staged CLI smoke chỉ đọc đạt, chưa nghiệm thu GUI/native Linux thực tế. Windows/macOS native **NOT_RUN**. W01–08, QA-01/02 (P0), QA-03 (P1), IME/AT/WM/DPI thật, crash/recovery và filesystem/xuất PDF thực là riêng. Synthetic/CI/kiểm tra gói tĩnh không phải ký nghiệm thu release. |

**Gói Linux candidate (chỉ kiểm tra tĩnh, 27/12/2026):** nguồn `48f58bca2685a868be95f7cc35268fcd7bd6ce95`, tree `c093b0abf8b442bbf11a67a50eb69f2d6c2ebc56`; gói Debian 0.1.0 amd64, 35.739.060 byte, SHA-256 `5c58dce693054b10ec2c71817005a286266d81979e3da7b232de7d5b1054e85c`. Cả hai binary là ELF64 x86-64, GLIBC tối đa 2.39; SHA-256 GUI `77d45899706c55d957d426c74d3ed8dcf3e797d958cc7c35d54efc58474b0d87`, CLI `aa56f33ce9b274344f70a0fce059e4b84f47e4edb635d922f0a007880d541ca2`. Đã kiểm đủ 13 dependency khai báo, desktop entry, icon và năm tệp giấy phép; giữ bằng chứng verifier multiarch lỗi ban đầu, verifier chỉnh đúng exit 0 được review độc lập. Hash binary đang cài không đổi. Staged CLI smoke chỉ đọc đúng SHA payload trên đã đạt: `--version`, `--help` và JSON bibliography synthetic từ thư mục (`--main main.tex`) lẫn tệp. Cả bốn lệnh exit 0, stderr rỗng; thư mục/tệp trả cùng JSON một mục sách đúng nguồn và không có vấn đề. Fixture và bản cài ban đầu không đổi; raw/outer/post thực tế 0, SHA-256 manifest receipt `15c2268b42f2c5f934c59a34c051e92c03e250e23a7e6a87df2000ef9135c063`. Không khẳng định mở GUI, cài đặt, rollback, phát hành release, chạy compiler, nghiệm thu GUI native/IME/AT/WM hay benchmark.

### Bảng thay đổi đã merge (PR81–127)

| PR | Commit main | Phạm vi |
|---|---|---|
| [#81](https://github.com/pho-suite/typeset/pull/81) | `bc7ec55` | Đồng bộ roadmap UI song ngữ với PR62–80 đã merge (tài liệu) |
| [#82](https://github.com/pho-suite/typeset/pull/82) | `51276b3` | Review pane: baseline tương tác và hình ảnh |
| [#83](https://github.com/pho-suite/typeset/pull/83) | `425bb7d` | History: baseline so sánh và hình ảnh |
| [#84](https://github.com/pho-suite/typeset/pull/84) | `57175a6` | History: Escape hủy nhãn đang focus |
| [#85](https://github.com/pho-suite/typeset/pull/85) | `921492c` | Search: baseline tương tác và hình ảnh |
| [#86](https://github.com/pho-suite/typeset/pull/86) | `2a415ab` | Search: trả focus editor khi điều hướng |
| [#87](https://github.com/pho-suite/typeset/pull/87) | `c755752` | Phân biệt chỉnh sửa chưa lưu và xung đột ngoài |
| [#88](https://github.com/pho-suite/typeset/pull/88) | `0a1c6ef` | Settings: baseline tương tác |
| [#89](https://github.com/pho-suite/typeset/pull/89) | `6241517` | Settings vừa cửa sổ hẹp |
| [#90](https://github.com/pho-suite/typeset/pull/90) | `b21800c` | Log/PDF: baseline guard tương tác |
| [#91](https://github.com/pho-suite/typeset/pull/91) | `16259d3` | Vô hiệu Copy log rỗng |
| [#92](https://github.com/pho-suite/typeset/pull/92) | `1ffb3b2` | M2: kiểm kê lệnh/đường vào synthetic |
| [#93](https://github.com/pho-suite/typeset/pull/93) | `95776f0` | VUX6: QA workspace/PDF synthetic |
| [#94](https://github.com/pho-suite/typeset/pull/94) | `ecad4cc` | Word Count: ID widget đo riêng |
| [#95](https://github.com/pho-suite/typeset/pull/95) | `5a5575b` | Layout: Escape trả focus |
| [#96](https://github.com/pho-suite/typeset/pull/96) | `2375095` | About: ID widget đo riêng |
| [#97](https://github.com/pho-suite/typeset/pull/97) | `13bf303` | Regex tìm dự án có giới hạn |
| [#98](https://github.com/pho-suite/typeset/pull/98) | `938d799` | Roadmap Fast Auto Compile/Page Preview (tài liệu) |
| [#99](https://github.com/pho-suite/typeset/pull/99) | `6527292` | Giữ staging chưa xác minh, biên dịch sạch |
| [#100](https://github.com/pho-suite/typeset/pull/100) | `0dedd95` | Copy project từ source đã lưu |
| [#101](https://github.com/pho-suite/typeset/pull/101) | `80bc2c2` | FAC0: harness và smoke 3 trang |
| [#102](https://github.com/pho-suite/typeset/pull/102) | `5ef3b68` | Table cells: guard chỉnh sửa/Undo |
| [#103](https://github.com/pho-suite/typeset/pull/103) | `e39c279` | Visual: thao tác ô bảng hỗ trợ |
| [#104](https://github.com/pho-suite/typeset/pull/104) | `4b7f467` | Visual: caption hình có kiểm tra |
| [#105](https://github.com/pho-suite/typeset/pull/105) | `4d34299` | Visual: thumbnail hình từ pin đã kiểm (Linux) |
| [#106](https://github.com/pho-suite/typeset/pull/106) | `449fe73` | Visual: đổi hình có Undo an toàn |
| [#107](https://github.com/pho-suite/typeset/pull/107) | `519fce4` | Visual: công thức đơn giản có kiểm và Undo |
| [#108](https://github.com/pho-suite/typeset/pull/108) | `a215505` | Nhãn References/local bibliography |
| [#109](https://github.com/pho-suite/typeset/pull/109) | `29ce2c3` | Nhãn Git và thao tác mạng chủ động |
| [#110](https://github.com/pho-suite/typeset/pull/110) | `39878d8` | AI: Preview Send đúng consent một lần |
| [#111](https://github.com/pho-suite/typeset/pull/111) | `f519b47` | Loại rich export khỏi roadmap (tài liệu) |
| [#112](https://github.com/pho-suite/typeset/pull/112) | `f6d4ac8` | AI: proposal nhiều tệp Apply/Undo đã review |
| [#113](https://github.com/pho-suite/typeset/pull/113) | `d9c521e` | Presenter: gắn vòng đời project/PDF |
| [#114](https://github.com/pho-suite/typeset/pull/114) | `8d1eec5` | FAC1a: publication đúng request active |
| [#115](https://github.com/pho-suite/typeset/pull/115) | `6a8c361` | FAC1b1: sự kiện Save đã xác minh |
| [#116](https://github.com/pho-suite/typeset/pull/116) | `cadaea6` | FAC2a: raster trang thấy trước, bỏ render cũ |
| [#117](https://github.com/pho-suite/typeset/pull/117) | `3216f00` | FAC1b2a: retire build sau ghi source có kiểm |
| [#118](https://github.com/pho-suite/typeset/pull/118) | `cbaa6a3` | FAC3 R0: phản ví dụ cache, thiết kế |
| [#119](https://github.com/pho-suite/typeset/pull/119) | `371d601` | FAC0: giao thức bằng chứng benchmark |
| [#120](https://github.com/pho-suite/typeset/pull/120) | `92870a3` | FAC1b2b1: retire build sau Reference/History |
| [#121](https://github.com/pho-suite/typeset/pull/121) | `e80a77d` | FAC1b2: retire build sau thao tác source đã biết |
| [#122](https://github.com/pho-suite/typeset/pull/122) | `e5c3020` | FAC1b3: freshness đúng request |
| [#123](https://github.com/pho-suite/typeset/pull/123) | `fe9f071` | FAC2b: giữ raster đúng scale cùng generation |
| [#124](https://github.com/pho-suite/typeset/pull/124) | `e8cccac` | F01 phase2: danh tính PDF/SyncTeX đã nhận |
| [#125](https://github.com/pho-suite/typeset/pull/125) | `7bdec3e` | FAC1b2 B4: import archive và xuất ZIP an toàn |
| [#126](https://github.com/pho-suite/typeset/pull/126) | `3af6d70` | FAC0: snapshot đã kiểm và chuẩn bị oracle |
| [#127](https://github.com/pho-suite/typeset/pull/127) | `48f58bc` | FAC0: handoff capture giới hạn, supervisor thuần |

## Kiểm kê lịch sử tới PR80 (giữ nguyên; trạng thái mới ở trên thay thế)

**Theo main đã rà soát:** `e30e678de4f27cbe647efb059b8cedfb863db473` (25/12/2026, PR22–80). Chỉ mục R0 tại một mốc, không tra PR trực tiếp, triển khai mới, nghiệm thu release hay cấp quyền cho việc sau. Kiểm kê PR22–59 trước đây trên `50a831a5076cac040ee41ad067fb4ee72afa617c` (24/12); giữ nguồn gốc lịch sử của code/bằng chứng dưới đây.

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
| Hướng visual | [#48](https://github.com/pho-suite/typeset/pull/48) là kế hoạch giao diện. Owner chọn style giống Overleaf với tím/lavender logo Typeset (không xanh lá), sau đó chốt chỉ cải thiện nhỏ, giữ pane bo góc tách biệt và khoảng cách. Baseline VUX-0a/0b, VUX-1 và chỉnh control editor/PDF VUX-2 theo phạm vi đã merge bên dưới. Candidate phẳng cũ không giao. Các state Search/Review/History/settings/log rộng hơn và nghiệm thu native còn mở. |
| Hướng feature/menu | [#49](https://github.com/pho-suite/typeset/pull/49) roadmap, [#54](https://github.com/pho-suite/typeset/pull/54) kiểm kê M0, M1a/M1b theo phạm vi đã merge; đường vào hiện tại trong [File/Edit](M1B-FILE-EDIT.vi.md) và [các root editor còn lại](M1B-OTHER-MENUS.vi.md). Giữ mọi lệnh lá cũ, guard, 22 ID palette/phím tắt; menu Dashboard vẫn riêng. M2 và nghiệm thu đường vào native toàn diện còn mở. |
| Dashboard | [Baseline VUX-0b4](VUX0B-DASHBOARD.vi.md) merge PR79 và [sửa nhãn/layout CTA lúc rỗng VUX-3a hẹp đã duyệt](VUX3A-DASHBOARD-CTA.vi.md) merge PR80 (`e30e678`). Giữ hai hành động cũ, guard registry/lifecycle; không đổi style Dashboard rộng hơn hay metadata. Geometry lúc có dữ liệu không đổi. |

### Các phần UI theo phạm vi đã merge (PR62–80)

Cột gate là số **test Rust pass/fail/ignored** thực của full gate local cuối, không phải số ca tham số hay test native. Tất cả PR dưới đây đã merge main; trang bằng chứng liên kết giữ đúng source từng lần chạy, cả quan sát trước tích hợp và giới hạn.

| PR và main | Phạm vi và kết quả focused/bằng chứng thật | Full gate local |
|---|---|---:|
| [#62](https://github.com/pho-suite/typeset/pull/62) `de12f7d` | [VUX-0a](VUX0A-BASELINE.vi.md): 24 compact / 32 PNG; editor mặc định synthetic | 938/0/13 |
| [#63](https://github.com/pho-suite/typeset/pull/63) `2e51427` | [VUX-1](VUX1-STYLE-EVIDENCE.vi.md): Palette logo và style button; 9 focused, 24 compact / 32 PNG | 949/0/13 |
| [#64](https://github.com/pho-suite/typeset/pull/64) `a1a5123` | [VUX-0b1](VUX0B-EDITOR.vi.md): 120 compact / 48 PNG các state editor thật | 950/0/14 |
| [#65](https://github.com/pho-suite/typeset/pull/65) `be68925` | [M1a-1](OVERLEAF-MENU-LEDGER.vi.md): Alias recovery và File active có guard (§9), giữ lối cũ | 954/0/14 |
| [#66](https://github.com/pho-suite/typeset/pull/66) `af024ab` | [VUX-2a](VUX2A-REFINED.vi.md): Chỉ nối hai nét rule; 48 PNG đối chiếu; giữ pane bo góc, tách biệt | 956/0/14 |
| [#67](https://github.com/pho-suite/typeset/pull/67) `d2bfd1c` | [M1a-2](OVERLEAF-MENU-LEDGER.vi.md): Dashboard Quit và thư viện tham khảo local toàn cục có guard (§10) | 958/0/14 |
| [#68](https://github.com/pho-suite/typeset/pull/68) `d654d63` | [VUX-0b2a](VUX0B-TOOLBAR.vi.md): Baseline 80 geometry / 160 hủy popup / 20 edit-Undo / 32 PNG | 959/0/15 |
| [#69](https://github.com/pho-suite/typeset/pull/69) `cae9c2e` | [VUX-0b3b](VUX0B3B-PDF-FIND.vi.md): 12 quan sát PDF Find compact, field/Close bị cắt, không nghiệm thu | 961/0/15 |
| [#70](https://github.com/pho-suite/typeset/pull/70) `b54085b` | VUX-2c1: Sửa PDF Find compact thật; 12 ca strict và hồi quy target cũ | 962/0/15 |
| [#71](https://github.com/pho-suite/typeset/pull/71) `ed282eb` | [VUX-2b1](VUX2B1-TOOLBAR.vi.md): Toolbar thích ứng; 80/160/20 đối chiếu control, 32 raster; 4 golden đã review | 966/0/15 |
| [#72](https://github.com/pho-suite/typeset/pull/72) `796d441` | [VUX-0b2b](VUX0B-ROOT-MENU.vi.md): 32 ca, 192 inventory root, 24 PNG; ghi lỗi mở palette bằng chuột lúc trước | 968/0/16 |
| [#73](https://github.com/pho-suite/typeset/pull/73) `3da2b6e` | [VUX-2b2](VUX2B2-POPUPS.vi.md): Heading/More 11 biến thể strict, 160/160 trả focus Escape, 32 PNG đối chiếu | 969/0/16 |
| [#74](https://github.com/pho-suite/typeset/pull/74) `d1ede6f` | [M1b palette](M1B-PALETTE-OPEN.vi.md): 32/32 chuột và AT riêng, 4 ca focused có gõ query thật | 970/0/16 |
| [#75](https://github.com/pho-suite/typeset/pull/75) `f78151e` | [M1b-1](M1B-FILE-EDIT.vi.md): 32 ca / 256 inventory menu con, 704 lệnh; 40 raster; giữ 23/22 lệnh File và 15 Edit | 972/0/17 |
| [#76](https://github.com/pho-suite/typeset/pull/76) `708bdbf` | [M1b-2](M1B-OTHER-MENUS.vi.md): Bốn root editor còn lại; toàn ma trận sáu root 32 ca / 602 inventory menu con / 2.152 lệnh; 24 PNG root + 44 con | 976/0/18 |
| [#77](https://github.com/pho-suite/typeset/pull/77) `8da8b32` | [VUX-0b3](VUX0B3-PDF-TOOLBAR.vi.md): Baseline 28 control / 36 raster, quan sát độ rộng/focus Zoom và mismatch Export sau hủy | 977/0/19 |
| [#78](https://github.com/pho-suite/typeset/pull/78) `c74c65a` | [VUX-2c2](VUX2C2-PDF-ZOOM.vi.md): 28/28 Escape trả focus, 4 ca gõ Zoom/Find, 36 cặp ảnh thật cùng base | 978/0/19 |
| [#79](https://github.com/pho-suite/typeset/pull/79) `f8273a5` | [VUX-0b4](VUX0B-DASHBOARD.vi.md): 28 geometry / 8 chuột / 4 dirty Resume / 32 PNG; quan sát nhãn Import bị cắt lúc rỗng | 979/0/20 |
| [#80](https://github.com/pho-suite/typeset/pull/80) `e30e678` | [VUX-3a](VUX3A-DASHBOARD-CTA.vi.md): 24 ca shell thật / 2 ca component hẹp, 32 PNG đối chiếu và 22 test snapshot thường; geometry lúc có dữ liệu không đổi, không đổi golden | 981/0/20 |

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
  tùy chọn, FP7 viewer native phụ. Literal search, source ZIP,
  Presenter, export PDF, references, Git local và AI đã có thật; các phần mở rộng chưa có.
  Không triển khai account, cộng tác từ xa, cloud storage chia sẻ, billing, đổi GPU/parser/
  backend hay tự gửi trong kế hoạch này.
- **Cập nhật phạm vi (26/12/2026, không phải audit main mới):** đề xuất FP7b xuất Markdown,
  HTML và DOCX bị loại khỏi roadmap Typeset đang triển khai, không phải hoãn. Giữ xuất PDF,
  ZIP source và Presenter hiện có; viewer PDF native phụ tùy chọn vẫn là quyết định R3 riêng.
  Xem [roadmap tính năng](OVERLEAF-FEATURE-ROADMAP.vi.md). SHA đã audit, bằng chứng đã giao
  và các kết quả lịch sử phía trên không đổi.

## 4. Các phần còn lại cần review (không cấp quyền triển khai)

Phần Dashboard hẹp VUX-3a owner duyệt đã hoàn tất (#80). Head review đúng `ff1070dae553e5c9cb40032447025ac223777058` đạt full gate 981 pass/0 fail/20 ignored (inventory engine 372/project 37/UI 482), cả hai CI SUCCESS; cây merge giống hệt. Không suy ra quyền redesign Dashboard rộng hơn. Header/table/search có dữ liệu trong mẫu R0 đã vừa; giữ card, row, lựa chọn, registry và handler.

1. **VUX-4 (R0 bằng chứng rồi R1 theo phạm vi):** duyệt riêng phần Search/Review/History panel/layout. Chụp trước các state synthetic có dữ liệu/rỗng/review/history/diff, dirty/stale có kiểm; không dùng tài liệu thật. Giữ Accept/Reject/Undo/Restore, semantics editor, anchor review và format portable. Gom menu root M1b đã giao; không mở lại chỉ để style trùng.
2. **VUX-5 (R0 bằng chứng rồi R1 theo phạm vi):** review riêng Settings và log/PDF affordance, gồm giới hạn build/freshness/receipt-first/no-clobber/Export sau Cancel. Sửa compact PDF Find và Zoom đã merge theo duyệt; không đổi trust/ghi/lưu/quyền dưới phạm vi visual.
3. **M2 và VUX-6 (R0 QA):** đối chiếu đường vào hiện tại, 22 ID/chord, state bật/tắt/check, quyền sở hữu phím, hủy an toàn, invariant state/raster sau phần liên quan. Hoàn tất ma trận synthetic rộng hơn và review native W01–08, QA-01/02 P0, QA-03 P1 trên hệ hỗ trợ. Test package/open/save/crash-recovery, IME/AT/WM thật; không suy từ headless. Toolbar/insert mở rộng tùy chọn, breadcrumb, performance và I/O chậm thật tách phạm vi.
4. **FP2–FP7 / R2/R3 còn lại:** giữ đề xuất và gate risk riêng trong kế hoạch feature/bảo mật; không suy ra duyệt hay đổi native/backend/network tự động.

**Ranh giới review/phê duyệt:** từng phần PR riêng, reviewer độc lập, đúng base/head, risk,
bằng chứng/giới hạn, gate không đổi `REQUIRE_SNAPSHOTS=1 ./scripts/security-check.sh`, cả hai
CI xanh và không còn P1/P2 trước merge. Không tự review hay hạ gate; ghi rõ QA release native.
R1 ở đây chỉ điều hướng/style, không đổi ngữ nghĩa bảo mật. Thay đổi persistence/ghi source/
registry/mạng/phạm vi AI cần R2 duyệt riêng, threat-check/test âm/review độc lập; đổi quyền/xác
nhận build, dependency/rev/CI/chính sách release, backend/viewer native phụ hay dịch vụ cloud
là R3 riêng do người có thẩm quyền duyệt (xem [SDLC an toàn](SECURE-SDLC.vi.md)).
Duyệt các sửa R2 phạm vi hẹp đã qua không cấp quyền làm tính năng tương lai.
