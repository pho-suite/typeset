# Định dạng trao đổi góp ý cục bộ (P2) — đề xuất thiết kế

**Trạng thái:** codec wire giới hạn R2-1, envelope local riêng đã kiểm cùng
primitive merge/backup R2-2, thao tác local ID ổn định thuần R2-3A và adapter
snapshot/preview đã kiểm R2-3B1 đã triển khai. R2-3B2 nối controller Review local
thật: v1 local vẫn mặc định đến khi người dùng preview và xác nhận nâng cấp rõ ràng.
Chỉ sau nâng cấp mới bật sửa local có phiên bản, điều hướng và quyết định có bảo vệ.
R2-3C2 bật nhập gói portable rõ ràng trong dự án đã nâng cấp bằng preview C1
đã kiểm; R2-3D3 bật xuất portable v2 rõ ràng và retry receipt qua D2.
Dự án legacy giữ luồng v1. QA offline đầu-cuối/picker/nền tảng/AT native còn mở. Không tự nâng cấp, mạng, lệnh trao đổi CLI/MCP hay tự lưu nguồn.
English: [REVIEW-EXCHANGE.en.md](REVIEW-EXCHANGE.en.md).

## 1. Mục tiêu và phạm vi

Trao đổi tệp góp ý thủ công giữa các bản sao của một dự án cục bộ. Đơn vị cần trao đổi là luồng góp ý, các trả lời, đề xuất thay thế và phiên bản nguồn được góp ý. Nhập lại cùng gói không tạo bản sao; nhận phiên bản sau hoặc phân nhánh không làm mất trả lời hay trạng thái. Không tài khoản, dịch vụ định danh, máy chủ, đồng bộ cloud, gọi mạng, tự lưu nguồn, biên dịch hay tự gửi tệp trong tính năng này.

Hiện `comments_store.rs` lưu danh sách trần cục bộ và xuất `{"version":1,"comments":[...]}`, đồng thời đọc danh sách trần. Trả lời có cha tùy chọn bằng **chỉ số mảng**, gồm cả biểu diễn chuỗi cũ. Merge hiện tại dò trùng theo tệp/khoảng/nội dung/đề xuất, không phải ID ổn định hay phiên bản trả lời/trạng thái. Review cục bộ có quyết định Pending/Accepted/Rejected bền vững và receipt Undo chính xác chỉ giữ trong bộ nhớ. Pending không chứng minh nguồn đã lưu. Ranh giới đó phải được giữ khi nâng định dạng.

## 2. Đề xuất JSON di động v2

JSON UTF-8, một object gồm đúng các khóa bắt buộc sau; trường nullable bên dưới luôn có mặt, dùng JSON null. Không số thực, khóa object trùng, trường v2 không biết hoặc phiên bản không biết. Từ chối bản ghi/ID lỗi, ID luồng/trả lời trùng, vòng lặp và digest không khớp thay vì âm thầm bỏ qua. Thứ tự trường/mảng JSON và khoảng trắng không mang định danh; cách mã hóa chuẩn ở §3. Đuôi tệp chỉ là tiện ích, không phải bằng chứng quyền.

```json
{
  "format": "pho-typeset-review-exchange",
  "version": 2,
  "series_id": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "exchange_id": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
  "previous_exchange_id": null,
  "manifest_sha256": "36b0d59c532de3165c164c3680d348e5cb511ee237ac5107369bc3e823619cee",
  "payload_sha256": "de0099905e11380d843449b4544a0514801882b84cd3ad6f18d84885f1bddb86",
  "source_versions": [
    {
      "path": "chapters/intro.tex",
      "byte_len": 14,
      "sha256": "ea791326b05a3f6d0ff824eaab56932916ebbeb0c95a45cc23fdba3206621c85"
    }
  ],
  "threads": [
    {
      "thread_id": "cccccccccccccccccccccccccccccccc",
      "revision": "a769a786ffee1e52bc22108383a3a6cb1abff46a9894b3076042dfd9ff7c21ff",
      "base_revision": null,
      "anchor": {
        "path": "chapters/intro.tex",
        "source_sha256": "ea791326b05a3f6d0ff824eaab56932916ebbeb0c95a45cc23fdba3206621c85",
        "start_char": 6,
        "end_char": 13,
        "quote": "Results"
      },
      "body": "Clarify the result.",
      "proposal": "Findings",
      "status": "open",
      "replies": [
        {
          "reply_id": "dddddddddddddddddddddddddddddddd",
          "parent_reply_id": null,
          "revision": "efef46d1747e269ce4ff08eb371b03bcc759021d329d5dbcdee8e4c54375ea4d",
          "base_revision": null,
          "order_hint": 0,
          "body": "Will review."
        }
      ]
    }
  ]
}
```

Đây là vector tương thích tổng hợp: byte UTF-8 nguồn chính xác là `Intro\nResults\n` (14 byte, LF), khoảng [6,13) chọn “Results”. Các ID hex lặp chỉ là giá trị test minh họa, không phải cách sinh ID. Digest được tính bằng framing tại §3.

| Trường | Ý nghĩa |
|---|---|
| `format`, `version` | Dấu nhận diện cố định, số nguyên 2; tách v1 cũ. |
| `series_id` | ID mờ của một chuỗi trao đổi cục bộ. Người dùng liên kết rõ ràng chuỗi với dự án cục bộ đã chọn; không suy ra định danh dự án toàn cục. Một dự án có thể có nhiều chuỗi. Luồng đã đăng ký thuộc một chuỗi; đưa sang chuỗi khác là sao chép rõ ràng với ID luồng/trả lời mới. |
| `exchange_id`, `previous_exchange_id` | ID một gói phát hành và ID gói trước tùy chọn trong chuỗi (gợi ý dòng phiên bản, không cấp quyền). Payload/phiên bản mới có ID mới; thử lại đúng gói đã phát hành giữ ID. |
| `source_versions` | Danh sách bộ ba đường dẫn tương đối dự án + số byte nguồn chính xác + SHA-256 được tham chiếu, có thể có các revision khác nhau của cùng tệp. Không chứa toàn bộ tệp nguồn. |
| `manifest_sha256`, `payload_sha256` | Fingerprint manifest và gói được tính lại. Chứa độ dài nguồn, neo, nội dung, đề xuất, trạng thái, định danh/cha/thứ tự trả lời và revision qua mã hóa quy định. Không phải chữ ký. |
| `thread_id`, `reply_id` | ID mờ, ổn định, độc lập với nội dung, tọa độ, thứ tự danh sách và trạng thái. 32 ký tự hex thường từ 128 bit ngẫu nhiên sinh một lần bằng cơ chế ngẫu nhiên OS đã duyệt. Phạm vi (chuỗi, luồng), ID trả lời duy nhất trong chuỗi và cha thuộc cùng luồng. Va chạm hoặc tái dùng mâu thuẫn là lỗi/xung đột, không phải chứng minh định danh. Không tên máy, đường dẫn tuyệt đối, ID suy từ timestamp hay tài khoản. |
| `revision`, `base_revision` | Revision nội dung (64 hex thường SHA-256) và revision tiền nhiệm trực tiếp, hoặc null khi tạo. Phần lõi luồng và trả lời có revision độc lập. Sửa/trạng thái/neo lại tạo revision mới với revision trước làm base; xuất/nhập nội dung không đổi không tạo revision mới. |
| `anchor` | Đường dẫn tương đối chính xác, fingerprint phiên bản nguồn gốc (null = tách neo/chưa xác minh rõ ràng), vị trí ký tự scalar đầu bao gồm/cuối loại trừ, đoạn trích chính xác không rỗng. Fingerprint không null phải tham chiếu đúng một đường dẫn+hash trong `source_versions`; mỗi bộ ba manifest phải được ít nhất một neo không tách rời tham chiếu (không đọc manifest không liên quan). |
| `body`, `proposal`, `status` | Góp ý không trắng; đề xuất thay thế hoặc null (thay bằng chuỗi rỗng là đề xuất xóa hợp lệ); trạng thái góp ý chia sẻ chỉ open/resolved. **Không** Pending/Accepted/Rejected hay trạng thái Undo. |
| Trả lời `parent_reply_id`, `order_hint`, `body` | Null nghĩa là trả lời luồng gốc; nếu không, ID trả lời đang có trong cùng gói/luồng. Cha và gợi ý thứ tự tạo không âm bất biến theo ID trả lời; hiển thị cha trước con, các anh em theo order hint rồi ID. Order hint không phải thời gian hay quyền ưu tiên. Nội dung không trắng. |

Trạng thái chia sẻ khác projection resolved của bản ghi local khi quyết định local được bảo vệ. Khi migrate, cờ resolved cũ thành gợi ý góp ý open/resolved, không phải khẳng định chấp nhận. Quyết định Review local sau đó không âm thầm phát hành revision trạng thái chia sẻ: preview xuất hiện trạng thái chia sẻ và cho người dùng chọn phát hành cập nhật resolved/open rõ ràng, không đổi hay lộ quyết định local.

ID chỉ nối các phiên bản trong chuỗi được liên kết rõ ràng. ID và SHA-256 không xác thực người góp ý, tác giả, máy, quyền sở hữu nguồn hay mức tin cậy. Không last-writer-wins theo đồng hồ; bên gửi có thể giả ID, trạng thái, base hoặc hash. Tên, quy gán tác giả và thứ tự thời gian thực ngoài phạm vi.

### Ranh giới nguồn và neo

Đường dẫn di động chuẩn dùng thành phần bình thường UTF-8, phân cách đúng dấu gạch chéo thuận; từ chối tuyệt đối, tiền tố drive/UNC, thành phần rỗng/dấu phân cách lặp, dấu chấm/cha, gạch chéo ngược, colon/ADS, NUL/ký tự điều khiển, ký tự ASCII Windows cấm `< > " | ? *`, khoảng trắng/dấu chấm cuối thành phần và bí danh thiết bị dành riêng Windows (không phân biệt hoa/thường: CON, PRN, AUX, NUL, COM1–9, LPT1–9, dạng chữ số trên, CONIN$, CONOUT$, kể cả dạng có đuôi). Không case-fold, chuẩn hóa NFC, giải mã URL, mở rộng tilde hoặc sửa thành đường dẫn khác. Cần cách viết đúng và membership duy nhất trong chỉ mục của gốc dự án đang mở được ghim, dùng traversal Review đã kiểm tra (nguồn thường, UTF-8 có giới hạn; không theo symlink cuối/thư mục cha, reparse point, FIFO hoặc root bị thay). V2 ban đầu trao đổi nguồn TeX/Typst/Bib/Class/Style trong chỉ mục; góp ý cục bộ ngoài tập này giữ local hoặc xuất tương thích legacy, không âm thầm bỏ sót. Chỉ đọc tệp được chọn rõ ràng và được tham chiếu.

Digest nguồn là SHA-256 trên byte UTF-8 chính xác (gồm BOM, LF/CRLF và dấu xuống dòng cuối), không phải văn bản hiển thị hoặc đã chuẩn hóa. Đường dẫn và số byte là một phần định danh phiên bản. Neo tách rời có digest null; không bịa fingerprint lịch sử. Góp ý cũ chỉ gắn phiên bản mới sau khi neo lại đã kiểm tra hoặc người dùng xác nhận rõ ràng khoảng chính xác trên mẫu nguồn hiện tại đã chọn. Có thể gửi digest lịch sử đã lưu với neo gốc dù nguồn hiện tại khác; ghi rõ phiên bản, không thay hash bằng phiên bản hôm nay. Chỉ khớp đoạn trích cũ không chứng minh khớp phiên bản tệp.

Preview nhập báo **khớp phiên bản và đoạn trích duy nhất chính xác**, khác phiên bản/neo mơ hồ, neo tách rời/nguồn không khả dụng, xung đột buffer dirty với đĩa hoặc recovery chưa xử lý. Offset Unicode đếm scalar, không phải byte, grapheme hay UTF-16; độ dài khoảng phải bằng số scalar của đoạn trích; xác minh nội dung gốc chính xác và tính duy nhất kể cả lặp chồng lấn. So với buffer mở sau khi kiểm tra; mẫu dirty phải ghi rõ và kiểm với byte đĩa đã lưu/gốc qua ranh giới bảo vệ từng tệp trước khi gắn neo có thể thao tác. Nếu không kiểm được, giữ góp ý chỉ đọc/tách neo đến khi neo lại rõ ràng. Không đọc đường dẫn ngoài phạm vi hay dùng trình mở theo đường dẫn chung. Không khớp vẫn chỉ là metadata dù đoạn trích khớp chính xác hoặc di chuyển duy nhất. Không tự chuyển/neo lại từ manifest nhập.

## 3. Digest tất định (quy định)

Không hash serialization JSON tùy ý. Dùng framing nhị phân có kiểu sau để đồng nhất ngữ nghĩa độc lập định dạng và thứ tự khóa:

- `U(n)` = số nguyên 64 bit không dấu big-endian; `S(s)` = U(số byte UTF-8 chính xác) tiếp theo byte UTF-8; `O(s)` = byte 0 nếu null, nếu không byte 1 theo S(s); `A(items)` = U(số phần tử) tiếp theo phần tử đã mã hóa. Không chuẩn hóa văn bản. `H(domain, fields...)` = hex thường SHA-256 của S(domain) theo các trường mã hóa nối tiếp. Digest và ID trong S/O là chuỗi hex thường.
- `manifest_sha256 = H("PHO-REVIEW-SOURCES/2", A(S(path), U(byte_len), S(sha256)))`, mỗi phần tử mảng là các trường nối tiếp trên; sắp theo byte UTF-8 đường dẫn rồi hash. Từ chối phần tử đường dẫn+hash trùng.
- `revision` lõi luồng = `H("PHO-REVIEW-THREAD/2", S(series_id), S(thread_id), O(base_revision), S(anchor.path), O(anchor.source_sha256), U(start_char), U(end_char), S(quote), S(body), O(proposal), S(status))`. Revision trả lời độc lập cố ý với revision lõi luồng.
- `revision` trả lời = `H("PHO-REVIEW-REPLY/2", S(series_id), S(thread_id), S(reply_id), O(base_revision), O(parent_reply_id), U(order_hint), S(body))`.
- `payload_sha256 = H("PHO-REVIEW-PACKET/2", S(series_id), S(exchange_id), O(previous_exchange_id), S(manifest_sha256), A(thread_entries))`. Mỗi phần tử luồng gồm S(thread_id), S(revision), A(reply_entries); mỗi phần tử trả lời gồm S(reply_id), S(revision). Sắp luồng và trả lời trong từng luồng theo byte ID. Tính lại mọi digest lồng nhau trước khi chấp nhận gói. Digest không chứa chính nó.
- Nội dung thuộc revision đã biết phải khớp trường chuẩn đã lưu, không chỉ hash hay base bên gửi khai báo. Liên kết base không tự tham chiếu, tạo vòng hay trỏ entity khác khi đã biết. Base không biết nghĩa là phân nhánh, không chứng minh tiền nhiệm.

SHA-256 chỉ làm fingerprint phiên bản. Workspace đã dùng SHA-256 ở setup và có primitive ngẫu nhiên trong lockfile, không nhất thiết là dependency trực tiếp của Review. Thiết kế này không thêm, đổi pin hay bật chúng; triển khai sau phải xác định primitive/wiring hiện có đã được duyệt, hoặc xin duyệt riêng thay đổi manifest/dependency theo R3. Không tự viết crypto, dùng FNV/gợi ý phiên bản để cấp quyền trên nguồn, hay khẳng định xác thực toàn cục.

## 4. Preview và merge khi nhập — không ghi đè âm thầm

1. Sau khi người dùng chọn JSON, phân tích/xác minh một gói có giới hạn qua ranh giới đọc store đã kiểm. Kiểm ID, đồ thị cha, trường và mọi digest. Chọn rõ dự án đang mở và liên kết chuỗi; ánh xạ chuỗi khác/mâu thuẫn không tự chuyển. Preview tất cả đề xuất thay đổi metadata, phiên bản trả lời/trạng thái, đường dẫn đích chính xác, nguồn khả dụng và diff trích dẫn/thay thế. Không ghi nguồn, mở tab, checkpoint recovery hay tự chấp nhận khi preview.
2. Đối chiếu state cục bộ bền vững mới đọc, không dựa hộp thoại/cache UI cũ. Lập kế hoạch thuần cho cả gói. Không nhập một phần khi dữ liệu lỗi/vượt giới hạn. Kiểm lại định danh dự án đã bảo vệ, state/quyết định chính xác, byte tệp đã chọn, mẫu nguồn/trạng thái neo và giới hạn khi Xác nhận; nếu thay đổi thì hủy và hiện preview mới. Chỉ commit metadata dưới khóa dự án hợp tác hiện có, một lần thay state cục bộ nguyên tử đã stage, xác minh và giới hạn trong thư mục state riêng đã kiểm. Kiểm lại byte/định danh kỳ vọng chính xác, từ chối link/tệp đặc biệt hay thư mục bị thay khi commit; ưu tiên helper nguyên tử/dựa thư mục đã kiểm và ghi rõ giới hạn nền tảng. Báo không chắc chắn sau commit có thể đã xảy ra rồi đọc lại state đã kiểm, không thử lại mù. Không bảo đảm CAS với tiến trình ngoài hay ghi recovery store.
3. Áp dụng bảng tất định sau lên định danh gộp (chuỗi, luồng, trả lời nếu có). Hợp các trả lời ID khác nhau độc lập; xung đột một trả lời không xóa trả lời khác. Giữ thứ tự hiển thị cục bộ hiện có, nối anh em mới theo order hint/ID tất định, luôn cha trước con. Vắng mục không nghĩa là xóa.

| Điều kiện | Kết quả dự kiến (hiện trước Xác nhận) |
|---|---|
| Exchange ID đã biết và payload chuẩn giống hệt | Không thao tác. Cùng ID khác payload là xung đột cứng: từ chối gói, giữ receipt và dữ liệu gốc. Exchange mới nhưng toàn revision đã biết là trùng/không đổi dữ liệu; ghi receipt chỉ sau xác nhận rõ ràng. |
| ID luồng/trả lời chưa biết, nội dung hợp lệ | Thêm một lần với định danh nhận được. Nguồn khác/neo không biết là metadata không hành động được, không cấp quyền sửa nguồn. Cha trả lời phải trong cùng luồng, không bịa cha. |
| Entity đã biết, revision/nội dung giống hệt | Không thao tác; revision cũ đã biết không thay bản đang hoạt động. |
| Base trực tiếp vào đúng revision local đang hoạt động, không có quyết định/neo local bị bảo vệ hoặc xung đột | Sau preview, fast-forward revision metadata của riêng lõi/trả lời, giữ dòng phiên bản. Thêm trả lời độc lập. Neo/đề xuất/phiên bản đổi trên nguồn khác hoặc không khả dụng được giữ chờ xung đột/neo lại rõ ràng, không thể thao tác nguồn. Trạng thái chia sẻ chỉ đổi như metadata đã duyệt, không phải quyết định local. |
| Base chưa biết, base đã biết nhưng phân nhánh, cùng ID entity khác nhánh, cha/thứ tự trả lời bất biến bị đổi, hoặc gói hợp lệ đến sai thứ tự | Giữ phiên bản local đang hoạt động, bảo toàn toàn bộ biến thể nhận (nội dung, trích dẫn, đề xuất, trả lời, trạng thái, base, nguồn gốc). Hiện cả hai lựa chọn. Không nhân đôi luồng có thể thao tác hoặc bỏ trả lời nhận. Dòng phiên bản biết sau có thể giúp người dùng giải quyết, không tự chọn thắng theo timestamp hay quan hệ bên gửi tự khai. |
| Bản ghi local Pending/Accepted/Rejected | Ghim chính xác bản ghi/quyết định local, cả trích dẫn, đề xuất, thứ tự trả lời và trạng thái. Giữ trả lời/lõi/trạng thái nhận như biến thể chỉ đọc riêng trong **cùng** envelope metadata local; không hiện như cập nhật bản ghi được bảo vệ hoặc đổi resolved local. Người dùng có thể xem và xử lý thủ công (điều khiển Review local hiện có); nhập không gắn receipt Undo, xóa Pending, đánh dấu Accepted/Rejected, áp dụng lại đề xuất hay suy ra chỉnh sửa đã lưu từ nội dung nguồn. |
| Entity từng bị xóa local (tombstone) | Hiện “đã xóa trước đó”; không hồi sinh khi nhập lại. Người dùng có thể khôi phục/sao chép rõ ràng sau đó. V2 không có lệnh xóa; luồng/trả lời bị bỏ khỏi gói không phải tombstone. |

UX xung đột: hiện hai phiên bản đầy đủ và quan hệ đã biết. Người dùng có thể giữ bản local đang hoạt động, chọn rõ biến thể metadata (chỉ bản ghi không bảo vệ, state mới và neo hợp lệ), hoặc sao sang luồng riêng với ID ổn định mới và nguồn gốc đã ghi. Giữ các biến thể/dòng lịch sử khác kể cả sau khi chọn bản hoạt động, trong giới hạn. Neo lại hoặc xử lý quyết định local là thao tác rõ ràng riêng; chấp nhận đề xuất **chỉ** qua giao dịch Review chưa lưu hiện có sau khi kiểm lại chính xác phiên bản/nguồn/khoảng/đoạn trích duy nhất hiện tại, không tự lưu nguồn. Resolved nhập chỉ là trạng thái góp ý chia sẻ, không phải chấp nhận. Import không gọi API sửa/lưu/build nguồn hoặc đổi loại trừ autosave/recovery.

## 5. State local bền vững và tương thích v1

ID ổn định, dòng phiên bản, biến thể xung đột và state nhập lại phải tồn tại sau mở lại/crash. Đề xuất **envelope local có phiên bản** ngay vị trí comments store dự án hiện có, không sidecar thứ hai gây rủi ro nhất quán giữa tệp. Trường ý niệm: `local_format`, `version`, `local_threads` (ID local/chuỗi/luồng/trả lời ổn định và projection đã xác minh của trường Comment/Reply hiện có), `versions` (revision lõi/trả lời và biến thể xung đột), `series_links` (liên kết dự án local), `received` (exchange ID + digest/receipt), `issued` (receipt phiên bản đã xuất), `legacy_aliases`, và `tombstones` local. Quyết định chỉ local và liên kết recovery ở local, không bao giờ di động; receipt Undo còn sống không serialize. Projection chỉ số trả lời phải kiểm ID cha ổn định và giữ thứ tự cũ, sau đó thay đổi dựa ID ổn định.

Không tự nâng cấp khi chỉ mở Review. Migration opt-in rõ ràng có preview và bản sao tệp thường gốc chính xác dưới state riêng tư hiện có; đọc/xác minh danh sách thô, không âm thầm lọc quyết định hỏng/bản ghi trắng, gộp trùng mơ hồ, sửa đoạn trích, mất lồng/thứ tự trả lời/trạng thái hay diễn giải lại đề xuất đã chấp nhận. Migrate bản ghi hợp lệ bằng gán ID ổn định một lần và ánh xạ chỉ số cha cũ tất định tới ID trả lời (trả lời chuỗi cũ không có cha); giữ dữ liệu logic Comment và quyết định cũ chính xác, kiểm và đọc lại state mới. Nếu không hỗ trợ/hỏng/quá giới hạn/lỗi backup hay công bố, giữ state cũ chính xác hoặc báo không chắc chắn sau công bố; giữ nguyên nguồn và recovery. Bản app cũ phải từ chối envelope local không biết (không tự downgrade). Kế hoạch triển khai phải cập nhật mọi đường đọc/sửa/lưu/relocate/Accept/Reject local tuân bất biến quyết định được ghim; mỗi thay đổi có chủ ý ở lõi hoặc trả lời di động tạo revision riêng với revision đang hoạt động trước đó làm base; không dùng lưu toàn danh sách v1 chung làm mất ID hoặc biến thể.

Đọc object v1 và mảng góp ý trần với trường legacy đã mô tả và trả lời chuỗi/chỉ số. Coi mọi `decision` local trong input legacy không cấp quyền rồi bỏ trường đó; resolved cuối chỉ là gợi ý trạng thái chia sẻ, không phải chấp nhận local. Legacy không có ID ổn định hay chứng cứ phiên bản tệp. Dùng `legacy_digest = H("PHO-REVIEW-LEGACY/1", S(path), U(start), U(end), S(quote), S(body), O(proposal), S(status), A(reply_entries))`, status là open/resolved từ cờ resolved di động (không phải quyết định local), thiếu suggestion/replies dùng null/rỗng; mỗi phần tử trả lời gồm chỉ số cha tùy chọn (byte 0 nếu null, nếu không byte 1 theo U(index)) rồi S(body), thứ tự danh sách gốc. Trả lời chuỗi legacy ánh xạ cha null. Fingerprint nội dung di động đầy đủ gồm **mọi** trả lời, không chỉ khóa merge v1 thiếu trường; giữ fingerprint legacy→ID ổn định/receipt theo chuỗi trong cùng envelope local có giới hạn. Bản ghi đầy đủ giống hệt, không mơ hồ có thể liên kết một lần và nhập lại không thao tác. Định danh legacy tương tự nhưng trả lời/trạng thái/nội dung đổi chỉ là ứng viên: hiện cả hai, yêu cầu liên kết rõ ràng hoặc sao riêng, không dùng khóa merge cũ thiếu trường để bỏ qua/ghi đè. Bản ghi giống hệt nhiều lần mơ hồ hoặc cha legacy không hợp lệ/ngoài phạm vi/trỏ tới mục sau/tạo vòng hay đường dẫn sai không được tự sửa: từ chối gói và giữ tệp nhận để chỉnh. Neo nguồn legacy cần neo lại đã kiểm tra rõ ràng trước khi thao tác; không được suy fingerprint lịch sử. Giữ xuất legacy v1 rõ ràng dưới dạng bản tương thích mất một phần thông tin, sau preview cảnh báo ID, dòng phiên bản và xung đột không được chuyển; nếu biến thể chưa giải quyết không biểu diễn được thì cần v2 hoặc chọn rõ góp ý có thể biểu diễn. Không âm thầm san phẳng xung đột.

Chỉ xuất v2 khi chọn luồng/chuỗi rõ ràng và đích mới do người dùng chọn. Preview đường dẫn tương đối chính xác, trích dẫn, trả lời, đề xuất, phiên bản/digest, mẫu nguồn chưa lưu nếu có và metadata/ID local sẽ gán. V2 cho phép một revision mỗi ID entity trong một gói; nếu còn biến thể local chưa giải quyết, yêu cầu chọn biến thể rõ ràng (hoặc gói riêng) kèm danh sách biến thể không gửi, không san phẳng/xóa chúng local. Không xuất toàn bộ tệp nguồn hay root tuyệt đối, đường dẫn state/recovery/nháp, tài khoản, tác giả hay máy. Trích dẫn/góp ý/đường dẫn/hash tự nó có thể tiết lộ thông tin riêng tư; người dùng quyết định dữ liệu rời máy. Phiên bản không kiểm được lúc xuất giữ dấu tách neo/lịch sử, không bịa; đề nghị neo lại an toàn trước. Stage metadata ID/receipt đã xuất local trước khi công bố gói được chọn (một envelope), rồi công bố nguyên tử có giới hạn, không ghi đè trong thư mục cha đã chọn; không đè đích hiện có/symlink/FIFO hay sao chép tệp nguồn tùy ý. Nếu ghi tệp lỗi, báo rõ và giữ metadata/đề xuất; chỉ thử lại nội dung đã xuất giống hệt với cùng ID, nếu khác tạo ID mới sau xác nhận. Metadata local và tệp xuất là tệp riêng, không phải toàn bộ một transaction. Không hành động mạng/gửi; người dùng tự chuyển tệp.

### State riêng R2-2 đã triển khai (nền tảng)

Envelope dùng `local_format: "pho-typeset-local-review"`, `version: 2`, phân biệt `root`
riêng chính xác đã canonicalize, `rows`, `removed`, `series_links`, `cores`, `reply_versions`,
`received`, `issued`, `legacy_aliases`, `reply_tombstones`, `retained_variants` và
`local_reply_tombstones`. Mỗi hàng có ID local mờ, series/
enrollment tùy chọn (revision core/trả lời active), phép chiếu logic legacy và ID trả lời
local ổn định theo đúng thứ tự hiển thị, quyết định local nullable riêng. Migrate gán ID
độc lập kể cả hàng local giống hệt nhau; **không** dùng bộ giải mã portable, gộp bản ghi trùng
hay bỏ quyết định local. Không gán fingerprint nguồn lịch sử cho hàng legacy migrate.
Tombstone giữ nguyên hàng đã xóa và trả lời lá đã xóa cùng định danh/lịch sử.

Phiên bản core và trả lời lưu độc lập. Core giữ tuple manifest chính xác, gồm độ dài byte
đã khai báo; cùng path/hash khác độ dài là xung đột cứng giữa các gói dù revision core giống.
Receipt giữ tham chiếu revision core/trả lời chuẩn đủ phục dựng metadata gói đã nhận đầy đủ
(kể cả biến thể giữ lại), không sao toàn bộ body nhiều lần. Planner kiểm chủ thể/chu trình
base đã biết, cha/thứ tự active, tuple nguồn và mọi tham chiếu receipt. Revision đã giữ lại
không tự active khi nhập lại. Trả lời mới nối theo thứ tự xác định cha trước con; cha active
không khả dụng, đã xóa hoặc quá sâu thì giữ biến thể con. Fingerprint legacy hoàn chỉnh
chưa thấy cần chọn copy/associate rõ ràng (danh sách ứng viên có giới hạn); liên kết giữ
nguyên biến thể nhập, không sửa bản ghi local. Phép chiếu/revision active của quyết định
local được bảo vệ không đổi; không plan nào cấp quyền nguồn/quyết định. Ledger `issued`
được kiểm và nhận dạng replay, nhưng phát hành gói xuất vẫn thuộc R2-3.

Snapshot store đã kiểm gắn với root dự án đang mở thật, định danh thư mục state riêng,
định danh/byte/quyền của tệp hiện có đúng tên, và handle khóa recovery đang giữ đúng
tệp khóa hiện tại đã kiểm. Giữ descriptor tệp thường đang mở đến lần so sánh ghim cuối
(chống unlink/tái dùng inode trên Unix). Windows chỉ thả handle ghim đích bổ sung ngay
trước helper thay tệp đã kiểm cuối; giới hạn race không exchange vẫn áp dụng.
Chỉ load thiếu/raw/v2 là chỉ đọc. Plan nâng cấp rõ ràng cần ID
cung cấp riêng biệt, từ chối receipt acceptance engine đang sống, kiểm backup raw đúng
byte không ghi đè trong thư mục riêng hiện có trước khi thay danh sách cũ. Store chưa có
không có bản gốc để backup. Plan bị tiêu thụ khi công bố, stage/thay/đọc lại có kiểm tra,
giới hạn race nền tảng không exchange như History. Công bố chưa chắc chắn thì đọc lại
đã kiểm đúng vị trí ghim và báo quan sát, không khẳng định bền vững hay tự thử lại; giữ backup
raw đã xác minh. Không ghi nguồn/recovery. Test dùng root tổng hợp kiểm thay byte/định danh,
link/FIFO, thay khóa đang giữ, trùng/lỗi backup, giới hạn và chưa chắc chắn sau công bố.
Vẫn cần nghiệm thu native và kiểm receipt UI còn sống/mẫu nguồn mới.

### Thao tác local thuần R2-3A đã triển khai (nền tảng)

Thao tác local dùng ID hàng/trả lời local ổn định và yêu cầu đầy đủ hàng hiện tại chính
xác theo dự kiến, gồm revision enrollment, thứ tự cha và quyết định local. Công bố vẫn
yêu cầu snapshot store đầy đủ đã kiểm; hàng cũ hay phiên bản khác dù cùng văn bản
không được sửa. Hàng chỉ local có thể giữ tuple `local_source` từ mẫu nguồn chính xác
được chọn rõ ràng; hàng enrollment dùng tuple manifest của core. Hàng migrate vẫn
detached. Mẫu kiểm độ dài byte, digest, phạm vi scalar chính xác và trích dẫn duy nhất
trên văn bản cung cấp, không cấp quyền đường dẫn; controller sau này phải lấy nguồn
indexed mới có bảo vệ và chứng minh kiểm nguồn/recovery/receipt tương ứng.
Anchor nhập detached/sai phiên bản cần re-anchor rõ ràng đã kiểm trước khi accept,
không tự relocate. Sửa/trả lời/xóa thường từ chối hàng được bảo vệ.

Sửa core enrollment có chủ ý (body/proposal/status hay re-anchor rõ ràng) và sửa body
trả lời tạo revision có base trực tiếp; cha/thứ tự trả lời ổn định không đổi. Chỉ adopt
biến thể core đã biết cùng thực thể một cách rõ ràng với mẫu nguồn khớp chính xác;
adopt trả lời giữ nguyên cha/thứ tự. Mọi tổ hợp enrollment bị thay thế, kể cả phiên bản
local chưa phát hành, được giữ cùng hàng/series và tham chiếu revision active theo thứ
tự. Không prune khi chạm giới hạn; tổ hợp giữ lại tính vào giới hạn 4.000 bản ghi
phiên bản/provenance, trả lời lá chỉ local đã xóa giữ ID ổn định, cha và body trong
giới hạn tombstone. Không tự xóa con/đổi cha. Copy xung đột sang thread/series mới
riêng kèm provenance và phát hành gói xuất vẫn là thao tác preview rõ ràng sau này.

Plan quyết định local có tên: bắt đầu Pending hoặc ghi Reject, xóa đúng Pending
sau rollback đã xác minh, hoàn tất Pending sau Save rõ ràng đã xác minh, hoặc reconcile/
reopen sau xác nhận rõ ràng. Giữ core/trả lời portable, đề xuất và trạng thái chia sẻ.
Cờ `local_reopened` chỉ local có thể biểu đạt đề xuất mở local khi core enrollment
chia sẻ đã resolved; reopen không phải undo nguồn. Chỉ sửa trạng thái chia sẻ có chủ
ý mới thay trạng thái chia sẻ. Marker thuần không phải token Undo engine hay bằng
chứng nguồn đã lưu. Nối app sau này phải giữ nguyên giao dịch nguồn có bảo vệ,
recovery/checkpoint và ngữ nghĩa receipt live chính xác hiện có. Chưa đổi writer
legacy; chỉ bật migration khi mọi reader/writer local và caller quyết định dùng
cùng store versioned đã kiểm.

### Adapter local đã kiểm R2-3B1 (nền tảng)

`review_exchange_store/adapter.rs` cung cấp view đã kiểm missing/raw/versioned cho
controller sau này mà không chuyển đổi hay ghi. Preview migration giữ định danh tệp
trước/root/thư mục state riêng thực tế đã ghim, ID mờ đã chuẩn bị, hàng logic đề xuất
chính xác, số trả lời/quyết định và việc cần backup. Bỏ preview để hủy; confirm tiêu thụ
một lần, kiểm lại đúng snapshot ghim, từ chối receipt acceptance UI hay engine đang
sống và dùng backup raw không ghi đè đã xác minh và công bố từ R2-2. Thay tệp cùng byte
không phải cùng tệp. Công bố chưa chắc chắn không phải thành công hay quyền thử lại.
Chưa đổi writer UI legacy nào.

View versioned mượn đầy đủ hàng ổn định chính xác và chiếu trả lời theo ID local ổn
định và ID cha ổn định, không theo văn bản/chỉ số mảng. Status chia sẻ, quyết định local
và tuple nguồn lịch sử khai báo là riêng. Mỗi thay đổi local typed rõ ràng (thêm/sửa,
re-anchor, trả lời, xóa, adopt) tiêu thụ view đó tạo preview một lần; confirm kiểm lại
định danh và byte của store gốc thật. Đổi cả hàng không liên quan cũng làm preview
cũ hết hiệu lực. Không thêm lưu vector chung hay điểm phát hành portable.

Chỉ mẫu anchor/path đã chọn, qua reader tệp thường indexed có bảo vệ hiện có. Với
document live, đọc độc lập byte đã lưu có giới hạn và yêu cầu original khớp; document
clean cũng phải khớp text đã lưu. Recovery chờ xử lý hay baseline đĩa xung đột chặn
binding. Kiểm path literal, digest UTF-8 hiện tại, phạm vi scalar và trích dẫn duy nhất;
hàng detached/sai phiên bản vẫn không thao tác nguồn được tới khi re-anchor rõ ràng.
Thêm local chọn rõ binding hiện tại đã kiểm hoặc detached; lỗi không âm thầm thành
detached. Đọc mỗi path chọn một lần mỗi đợt lấy mẫu, giới hạn mỗi nguồn 8 MiB, tính tối
đa 64 MiB công lấy mẫu nguồn (kể cả kiểm anchor lặp lại); preview chỉ giữ metadata bằng
chứng. Confirm kiểm lại phiên bản live/đã lưu và dirty. Fingerprint không phải quyền
filesystem bền vững.

Preview Pending dùng bằng chứng binding mới đã kiểm tương tự, từ chối acceptance
đang sống/trạng thái reference đang chờ (kể cả draft References recovery có cờ
chưa restore hoặc dọn recovery sau Save chưa xác minh trên bất kỳ tệp nào); chỉ
có thể công bố marker bền vững không apply lại. Plan quyết định có tên khác yêu cầu điều kiện độc lập được controller
thực xác minh trước công bố. Adapter không sửa nguồn, tạo receipt Undo, xóa recovery
hay chứng minh Save/rollback thành công. B2 phải nối receipt live chính xác, giao dịch
nguồn có bảo vệ, loại trừ autosave, checkpoint đồng bộ, Save rõ ràng và reconcile hiện
có, bỏ mọi preview khi đổi project/session. Phải đổi tất cả caller sidebar/modal/
thêm/relocate/quyết định nguyên tử, giữ chế độ legacy đến upgrade xác nhận, và tắt
nhập/xuất v2 tới khi có triển khai preview/phát hành rõ ràng; B1 không bật migration một
phần. Test tổng hợp gồm hủy/trùng/quyết định/backup, thay tệp cũ cùng byte và toàn state
cũ, original dirty có bảo vệ và phiên bản đổi, recovery chờ, link/FIFO indexed, mơ hồ,
giới hạn lấy mẫu và chỉ công bố marker. B1 chưa bật đường UI/bàn phím/AT v2. Riêng controller Review Accept v1 hiện có dùng cùng guard
References chờ đầy đủ trước marker (gồm draft có cờ chưa restore và dọn recovery
chưa chắc chắn). Test AccessKit headless kích hoạt nút Accept legacy thật và kiểm
đề xuất, nguồn, recovery không đổi. Không bật v2.


### R2-3D1 planner phát hành thuần (chưa phải luồng xuất)

`review_exchange_store/issuance.rs` chuẩn bị một plan metadata typed bất biến và
preview gói v2 chuẩn đầy đủ cho series và tập hàng local hiện tại chính xác, khác
rỗng do người dùng chọn rõ ràng. Thread đã enroll cần chọn revision core và các
revision trả lời rõ ràng, tối đa một revision mỗi ID trả lời. Thiếu/khác chủ thể cha,
chọn trùng, hàng chính xác đã cũ, khác series, thread/trả lời đã xóa khi phát hành mới,
hay vượt cap byte/bản ghi thì từ chối cả plan. Không tự chọn biến thể active/mới nhất,
hợp trả lời, đọc dependency, dựng lại nguồn, đổi quyết định hay lưu cả danh sách.
Codec kiểm đồ thị và fingerprint chuẩn; sắp mảng theo định danh wire ổn định (tuple
nguồn theo path/hash) để mã hóa lặp lại được. Preview riêng liệt kê các revision core/
trả lời không gửi, composition active/retained/receipt đầy đủ không gửi, alias legacy
và ID trả lời legacy đã xóa local; bản ghi, biến thể, provenance và tombstone gốc
vẫn giữ trong envelope local.

Enroll **rõ ràng** một hàng local-only chưa được bảo vệ dùng ID thread/trả lời
portable mới từ pool có cap cung cấp, kiểm trùng với định danh local và trao đổi đã
có. ID local ổn định, phép chiếu chính xác, thứ tự/cha trả lời, liên kết legacy và
tuple nguồn đã khai báo vẫn giữ; neo portable dùng nguyên tuple cũ hoặc vẫn detached.
Shared status của thread đã enroll là status của core portable bất biến đã chọn,
không phải cờ resolved override local hay marker Pending/Accepted/Rejected. Planner
này không enroll hàng local-only được bảo vệ; copy/hòa giải nếu duyệt riêng cần
định danh/provenance rõ ràng và an toàn quyết định trước khi xuất. Không thêm chuyển
series/copy, enroll ngầm, xuất v1 lossy mới hay xóa local trong đợt này.

Preview nguồn phân biệt detached, lịch sử/không khả dụng, và khớp chính xác với
mẫu nguồn **được cung cấp** (gồm trạng thái chưa lưu cung cấp). Mẫu phải khớp
đúng neo literal đã chọn và tuple path/hash/length đầy đủ; không gán fingerprint
cho hàng detached, không neo lại biến thể cũ hay cấp quyền nguồn lâu dài. Controller
sau phải lấy bằng chứng live/đĩa indexed có bảo vệ mới và xác nhận lại; không cung
cấp mẫu thì giữ phiên bản lịch sử chưa xác minh. Không thêm tệp nguồn, toàn bộ văn
bản nguồn, root tuyệt đối, quyết định local, ID/phép chiếu local, trạng thái recovery,
cờ chưa lưu preview hay danh sách bỏ qua riêng vào gói portable. Path/quote/body/
đề xuất/trả lời portable được chọn tự nó nhạy cảm và cần xem trước.

Plan mới stage một receipt `issued` chính xác trong cùng envelope `LocalState`
có cap, gồm revision được chọn chuẩn và fingerprint manifest/payload. Link series
mới cần cho phép rõ ràng, exchange ID mới không trùng định danh đã giữ, predecessor
nếu có phải là receipt đã biết trong series đó. Không tái dùng ID đã nhận để phát
hành local. Tái dùng ID đã phát hành cùng nội dung chuẩn đầy đủ là plan metadata
không đổi; nội dung khác là xung đột cứng, không phải phiên bản mới của ID đó.
Retry rõ ràng cần receipt đã phát hành chính xác được giữ, kiểm toàn store và phục
dựng gói trước giống byte kể cả hàng local đã sửa/xóa sau đó; định danh thread/trả
lời đã xóa nếu có hiện trong preview riêng, không hồi sinh bản ghi. Hết cap không
prune receipt. Bỏ plan là Hủy. D1 không I/O hay sinh ID; typed plan tự nó không
có quyền công bố.

D2 phải nối preview biến thể/bỏ qua thực và xác nhận rõ ràng, kiểm lại store trước
đã ghim, project/session và bằng chứng đã chọn với không có receipt acceptance
đang sống, công bố metadata có bảo vệ trước rồi load/phục dựng receipt issued đúng
trước khi công bố đích không ghi đè có kiểm tra. Lỗi hoặc công bố metadata chưa chắc
chắn không cho quyền ghi gói hay thử lại mù quáng; mở lại state đã kiểm và xác nhận
lại. Công bố tệp wire là thao tác riêng, không transaction nguyên tử với metadata
local. Retry giống hệt là rõ ràng, không tự động. UI thật, kiểm đích, công bố tệp
portable và luồng hai project offline/bàn phím/AT/native chưa được D1 triển khai.
Xuất v1 lossy chọn bản biểu diễn được và copy xuyên series có thể quyết định riêng.
Test tổng hợp: 9 test D1, tổng 63/63 test engine `review_exchange` chọn lọc đạt trên
base B1, gồm encode/decode/retry local đúng hệt, tuple detached/lịch sử, trùng ID mới,
composition không gửi, status quyết định được bảo vệ/reopen local, cha/trả lời đã xóa,
chọn cũ, cap receipt và envelope mã hóa độc lập. Không nghiệm thu runtime/native.


### R2-3C1 adapter preview/xác nhận nhập portable có bảo vệ (chưa bật)

`review_exchange_store/import_preview.rs` giữ sống handle tệp thường và thư mục
cha thực đã chọn trước đọc có cap 512 KiB, kiểm chính xác byte/định danh/quyền và
giải mã portable chặt chẽ trước mọi đọc nguồn. Đường dẫn picker rõ ràng phải là path
local tuyệt đối đã kiểm; từ chối link/reparse/FIFO, thay tổ tiên, traversal và alias
stream/device nguy hiểm. Tệp hay thư mục thật khác dù byte giống không phải định
danh đã chọn. Selection cũng giữ store **versioned** đã kiểm thật, định danh root/state
dự án chính xác, main và revision editor; không nâng cấp store thiếu/raw. Selection
và tìm ứng viên legacy chỉ đọc. Series v2 phải khớp series người dùng chọn, link mới
vào project phải chọn rõ ràng; legacy cần series chọn và copy/associate rõ ràng cho
mỗi bản ghi mới. Không biến status legacy thành quyết định local, không nhập một
phần khi lựa chọn sai.

Preview one-shot tiếp theo nhận tập con path đúng trong gói, chọn rõ ràng và không
trùng; không mẫu path nào ngoài tập đó, không mở nguồn chỉ do chọn, decode hay tìm
ứng viên. Với mỗi path, dùng chỉ mục/đường dẫn chính xác có bảo vệ hiện có, root dự
án và ghim thư mục cha/tệp thường tương đối descriptor đã kiểm, đọc byte lưu tối đa
một lần và dùng chung kiểm live buffer/original và recovery chờ như B1. Ghim cha/tệp
nguồn giữ đến xác nhận, kể cả unlink/tái tạo cùng byte. Mỗi lần đọc cap 8 MiB và
tổng công việc mẫu tối đa 64 MiB: tính mỗi lần đọc thử (lỗi tính cả hạn mức đã xin),
mỗi kiểm neo literal và mỗi lượt proof phiên bản chính xác bổ sung **trước** khi
kiểm. Preview chỉ giữ fingerprint/length đã lưu/live, trạng thái dirty và bằng chứng
định danh/status, không giữ toàn nguồn. Path không khả dụng/chưa lấy mẫu không có
proof và chỉ là metadata. Phân biệt đúng tuple đã khai báo hiện tại và range literal
duy nhất, phiên bản lịch sử khác, neo detached, range hỏng và quote lặp; ngay cả
khớp literal duy nhất trên legacy/detached cũng không tạo fingerprint hay neo lại.
Proof mẫu rõ ràng cho phiên bản v2 đúng chỉ có thể tham gia merge metadata thuần
hiện có, không cấp quyền đi tới/chấp nhận. Không đọc path ngoài phạm vi, tự build,
sửa/lưu nguồn, ghi recovery hay mạng.

Confirm tiêu thụ preview gồm ghim/byte gói, StoreSnapshot thật, link/lựa chọn legacy,
bằng chứng path mẫu và ID cung cấp chính xác. Kiểm lại định danh root/store hiện tại,
khóa recovery đang giữ, state/receipt chính xác, main/revision và không receipt
acceptance controller/engine đang sống. Đọc lại gói đã chọn và chỉ nguồn được chọn
qua boundary đã kiểm; yêu cầu ghim tệp/cha đúng (với mẫu trước khả dụng), tuple đã
lưu/live, dirty và khả dụng/status khớp. Quan sát không khả dụng không chứng minh
nguồn không đổi. Tính lại plan thuần xác định với cùng input/lựa chọn/ID và yêu cầu
before/after/summary bằng nhau đầy đủ trước một công bố metadata có kiểm. Hủy bỏ
selection hay preview; confirm cũ/chưa chắc chắn tiêu thụ nó, không thử lại mù quáng.
Replay đúng hệt là no-op có kiểm. C2 sau phải bỏ preview khi đổi project/session,
nối file/project/series/lựa chọn legacy/path mẫu rõ ràng và preview thay đổi/diff có
xác nhận riêng, báo kết quả cũ/chưa chắc chắn. C1 chỉ là adapter engine chưa nối;
chưa bật UI/CLI/MCP hay migration/import runtime.
Mười bốn test tổng hợp mới của adapter đạt trong 77 test exchange tập trung trên
Linux, gồm hủy, chỉ đường dẫn đã chọn và cap tổng, gói nghiêm và thay thế identity
gói/store/nguồn cùng byte, dirty/recovery và acceptance đang sống, lựa chọn
legacy rõ ràng/nhánh được bảo vệ và replay đúng hệt.
Không tuyên bố QA native Windows/macOS hay khả dụng UI import.

### R2-3D2 adapter preview và công bố xuất có bảo vệ (chưa bật)

Selection xuất engine chưa nối giữ StoreSnapshot versioned thực tế cùng đường
dẫn local tuyệt đối **.json mới** do người dùng chọn rõ. Cần thư mục có thật đã
kiểm canonical (không theo link cha hay tạo thư mục), ghim identity thực tế và
kiểm tên chưa tồn tại không mở bất kỳ entry có sẵn, kể cả symlink/FIFO/thư mục/
alias. Chọn thư mục xuất bên ngoài project mở và thư mục cha state riêng của ứng
dụng (gồm alias host đã cấu hình); không tạo/thay file nguồn, settings, history
hay recovery của project. Từ chối tên device/UNC/ADS/traversal không hỗ trợ; không
ghi đè tên có sẵn.

Phát hành mới kiểm lựa chọn hàng/series/reply/core chính xác D1, ID, nhánh giữ
lại và gói chuẩn có cap trước lấy mẫu nguồn tùy chọn. Chỉ tập con đường dẫn tham
chiếu chọn rõ riêng mới được lấy mẫu qua C1 (ghim nguồn, tính chi phí literal/proof
có cap), tối đa 8 MiB/path và 64 MiB tổng, kiểm dirty original và pending recovery.
Chỉ phiên bản chọn chính xác và range duy nhất tạo mẫu cung cấp; lịch sử/không
khả dụng/detached vẫn hiện trong preview local. Preview hiện đúng nội dung portable,
nhánh không gửi và trạng thái nguồn local gồm mẫu chưa lưu, không thêm metadata
chỉ local vào byte gói. Lấy mẫu không đổi tuple nguồn, gói hay receipt issued.
Retry chọn rõ receipt issued có sẵn, dựng gói chuẩn ban đầu kể cả hàng/reply đã sửa/
xóa, **không** lấy mẫu nguồn gốc hay gán ID mới. Hủy giữ nguyên store và đích.

Confirm tiêu thụ preview chính xác; kiểm lại store/root ghim, thư mục cha đích và
tên chưa có, revision/main editor và guard acceptance sống, lấy mẫu lại chỉ path
được chọn với cùng ghim nguồn trước đó khả dụng, tính lại plan tất định cùng lựa
chọn/ID. Yêu cầu before/after state, receipt, preview và gói mã hóa bằng nhau. Công
bố receipt issued có kiểm trước. Mọi lỗi/chưa chắc chắn metadata dừng trước khi
stage file ngoài. Nạp lại cùng vị trí project/state riêng ghim và state dự kiến
đúng; kiểm receipt issued dựng đúng byte. Chỉ sau đó stage gói có cap trong cha
đích đã kiểm, kiểm lại store và cha/tên chưa có, công bố bằng rename độc quyền
không ghi đè hiện có (tương đối thư mục trên Linux/Android/Apple, exclusive trên
Windows), không fallback link/unlink kể cả filesystem/nền tảng không hỗ trợ,
đọc lại đúng byte qua ghim file stage thực tế (không phải file thay thế). Nếu
receipt đã kiểm nhưng bước file lỗi, giữ receipt,
phân biệt chưa thử công bố tên cuối với công bố có thể có nhưng chưa kiểm được,
báo receipt/path đã chọn để retry mới rõ ràng. Báo tên stage ứng viên đã tạo
chỉ để chẩn đoán; có thể còn chứa gói hoặc thuộc tiến trình khác. Tắt cleanup
stage ngoài ngay từ khi tạo; không unlink tên stage hay tên cuối chưa chắc chắn.
Không ghi đè, xóa, thử lại mù quáng hay phát hành lại; tên có sẵn cần chọn đường
dẫn khác. Hai file không phải giao dịch toàn cục. Tên stage vẫn có thể bị thay
bởi tiến trình local không hợp tác sau kiểm identity và trước rename độc quyền,
kể cả Unix; ghim file thực tế và đọc lại có cap phát hiện kết quả cuối không
khớp. Store hoặc cha cũng có thể đổi sau kiểm cuối. Không tuyên bố CAS xuyên
tiến trình mạnh hơn. Không đổi stage History/backup hiện có.
Không ghi nguồn/recovery, mạng, caller UI/CLI/MCP, tự lưu/build hay dependency
mới; C2/D3 còn cần lựa chọn UI rõ, preview riêng tư và confirm cùng trình bày lỗi/
retry. Xuất v1 mất dữ liệu có chủ đích và copy khác series vẫn là lựa chọn riêng,
không ngầm v2. Mười lăm test tổng hợp D2 mới đạt trong 92 test exchange tập trung
trên Linux, gồm hủy, output/riêng tư chính xác với nguồn dirty, đích không an toàn
và identity cũ, receipt trước/chưa chắc chắn, retry sau xóa không đọc nguồn,
nhánh giữ lại, thay tên sau kiểm và tái dùng tên cũ sau rename tất định,
no-replace nguyên tử và báo tên stage ứng viên giữ lại. Không tuyên bố QA native
Windows/macOS hay GUI export.


### Cutover runtime local R2-3B2

Mở Review không bao giờ tự nâng cấp store. Danh sách legacy giữ modal hiện có;
chỉ dialog sạch cho **Nâng cấp góp ý cục bộ…**, preview migrate raw-local chặt
chẽ phải khớp danh sách legacy hiện tại và đường store recovery đã kiểm thực tế.
Hiển thị số lượng, quyết định, yêu cầu backup chính xác và cảnh báo tương thích
app cũ. Cancel/Escape bỏ preview ghim không ghi. Confirm tiêu thụ snapshot thật
một lần, kiểm lại định danh/byte và receipt đang sống, chỉ công bố sau backup
raw chính xác đã xác minh. UI báo đường backup. Tệp hợp lệ khác dù cùng byte
vẫn là cũ. Store legacy hỏng/quá giới hạn không migrate, giữ nguyên bản gốc.
Không dùng codec portable để migrate nên giữ cả trùng local và quyết định local.

Xác định mode local từ tệp bình luận riêng hiện có: object phải qua reader v2
chặt chẽ hay từ chối, không fallback danh sách v1. Đổi project, vào dashboard
và nâng cấp xong/chưa chắc chắn xóa thế hệ UI; modal v2 giữ view adapter ghim
trong slot app một lần, không clone handle store. Close, Escape và Cancel khi sạch bỏ slot. Trường authored chưa lưu chặn chuyển
hàng/trả lời, điều hướng nguồn, đổi status/xóa/quyết định, release và đóng; có thể
sao chép hay loại bỏ rõ ràng. Save riêng một trường giữ mọi trường khác chưa
nộp, gắn với hàng dự kiến và ID trả lời ổn định chính xác; reload cũ giữ text còn
lại chỉ đọc thay vì tự gắn lại.
Kết quả modal legacy và góp ý thủ công/AI mang thế hệ project/mode; chỉ sao chép
read-only chỉnh sửa legacy cũ, không lưu đè v2 hay mở hộp chọn nhập/xuất từ kết quả
cũ. Gate mọi ghi cả danh sách legacy, từ chối object versioned. Xuất legacy chỉ
tạo tệp ngoài mới: parent canonical hiện có được chọn và định danh ancestor đã
kiểm phải ngoài root state riêng app và root recovery cấu hình (kể cả alias tới vị trí thực khác); không tạo thư mục, ghi đè
hay fallback. Stage ngoài dùng chung rename không ghi đè và đọc lại đúng byte qua ghim file
thực tế của D2, tắt cleanup và chỉ báo tên stage ứng viên để chẩn đoán khi lỗi;
không fallback link/unlink hoặc xóa tên chưa chắc chắn. Không có CAS toàn cục
khi thư mục hoặc tên stage bị đổi đồng thời có ác ý. Góp ý thủ công/AI
authored cũ, chưa xác minh hoặc lỗi giữ text nháp chỉ sao chép kể cả mode legacy.
Góp ý v2 và thêm/
sửa bình luận/trả lời/đề xuất/status/xóa dùng plan typed đúng snapshot. Thêm
binding đã kiểm phải khớp nguồn chính xác; thêm detached là lựa chọn riêng rõ
ràng. Sửa authored thất bại có thể sao chép bản nháp read-only, không tự công
bố lại. Không auto-relocate anchor có phiên bản; preview re-anchor/adopt nguồn
được chọn rõ ràng cần confirm riêng và mẫu mới có bảo vệ. Giữ ID, cha, phiên
bản trước và quyết định bảo vệ. Sửa status chia sẻ local có chủ ý không phải
Accept/Reject/Reopen.

Sidebar Review không modal chọn ID hàng ổn định kể cả trùng giống hệt, hiển thị
quyết định local và status chia sẻ riêng, chỉ đọc nguồn binding được chọn sau khi
kiểm state. Jump và Apply cần binding hiện tại chính xác, kiểm original dirty/
đĩa và không recovery chờ; detached/sai phiên bản cần re-anchor rõ ràng. Dialog
quản lý dùng ID trả lời ổn định và thao tác typed; trường modal chưa lưu chặn
acceptance, không sửa/xóa bản ghi bảo vệ. B2 chỉ local; C2/D3 bên dưới nối Nhập/Xuất portable.

Acceptance công bố marker Pending bền vững trước, rồi mở/kiểm lại đúng marker
và nguồn có bảo vệ cho giao dịch Review chưa lưu đơn lẻ hiện có. Receipt live mang
mode cùng marker Legacy/V2 chính xác; giữ loại trừ autosave, checkpoint recovery
đồng bộ, Undo đúng giao dịch và kiểm Save rõ ràng. Lỗi sau marker giữ đề xuất
và Pending để reconcile rõ ràng trừ khi rollback và checkpoint đã xác minh cho
phép xóa; lỗi metadata sau Save nguồn đã xác minh không báo sai là lưu nguồn
thất bại. Reconcile cần xác nhận riêng, snapshot hiện tại chính xác, nguồn không
dirty/chờ và nguồn lưu đã kiểm nếu đánh dấu accepted. Reopen không Undo nguồn.
Trạng thái References chờ đầy đủ chặn cả hai mode. Không thêm ghi nguồn, mạng,
endpoint, dependency hay quyền; Save nguồn rõ ràng hiện có vẫn do người dùng.

Test headless qua upgrade/cancel thật, byte backup nguyên vẹn, ID trùng ổn định
và re-anchor rõ ràng, acceptance/Undo/Save có bảo vệ, thao tác xuyên mode cũ và
thay tệp cùng byte, raw hỏng, marker pending qua discard/reopen, edit khác làm
Undo mất hiệu lực và Save nguồn so với lỗi công bố Review. Nghiệm thu native/
picker/AT/DPI còn mở. C2/D3 sau nối preview nhập/xuất portable, chọn chuỗi/biến thể
rõ ràng, liên kết/sao chép legacy, UI xung đột replay và phát hành; không flatten hay
fallback xuất v1 cho store v2. Copy khác chuỗi vẫn là phạm vi riêng.


### Runtime nhập portable rõ ràng R2-3C2

Chỉ dialog Góp ý local có phiên bản sạch mới có **Nhập góp ý…**. Snapshot
Manage ghim thật được kiểm trước hộp chọn tệp native rồi chuyển thẳng vào
selection nhập đã kiểm (không mở lại store thành một quyền độc lập).
Controller chỉ so project/session/thế hệ trong bộ nhớ và chấp nhận đang sống;
store typed ghim xác định mode có phiên bản, không đọc mode qua đường dẫn
trước kiểm định danh. Selection, tùy chọn và preview cuối dùng slot runtime một lần theo thế hệ; dialog hiển thị
bản sao dữ liệu/lựa chọn, không giữ handle. Trường authored chưa lưu chặn nhập;
kết quả cũ không bỏ trường nháp hay vượt mode/đổi dự án. Đóng, Escape, hủy
hộp chọn/preview hay đổi dự án bỏ pin thật. Không upgrade tự động, fallback raw
hay thử lại tự động.

Gói v2 hiển thị ID chuỗi chính xác; chuỗi mới cần liên kết rõ ràng. Gói v1
chặt chẽ hoặc mảng trần phải chọn chuỗi đã liên kết hoặc tạo chuỗi mới rõ ràng,
rồi chọn sao chép hoặc liên kết cho từng dấu vân tay mới. Nhãn ứng viên phân
biệt khớp chính xác, một phần và đã xóa, hiển thị ID local ổn định và nội
dung/quyết định đã chọn; liên kết giữ nguyên bản ghi local và toàn bộ biến thể
đến. Alias đã biết là liên kết nhập lại chỉ đọc. Cần dùng lại cùng chuỗi legacy
để nhận diện replay; không suy ra định danh tác giả toàn cục. Trường quyết định
legacy đến không trở thành quyết định local.

Mặc định **không lấy mẫu nguồn**. Chỉ đường dẫn tham chiếu trong gói được chọn
rõ ràng mới chuyển cho C1, không dùng đường dẫn nhập/tự gõ làm quyền. Hiển
thị dấu vân tay khai báo và mẫu, dirty/đã lưu, lịch sử/đã đổi/tách rời, không
khả dụng, khớp chính xác/mơ hồ/phạm vi sai hoặc chưa lấy mẫu (chỉ metadata).
Preview metadata cuối hiển thị riêng số thêm/liên kết/receipt/cập nhật/replay/
giữ lại/bảo vệ/đã xóa/liên kết legacy, body/đề xuất/trả lời đến và bản ghi
local đang dùng/trước đó khi có. Giữ phiên bản không hoạt động thay vì thay
thế ngầm; mẫu không cấp quyền Jump hoặc Apply. Đường dẫn dài xuống dòng
mà không đổi định danh, danh sách nguồn/chuỗi/ứng viên phân trang, chi tiết
và nội dung cuộn, footer thao tác tách riêng.

Confirm tiêu thụ preview, kiểm lại đúng định danh store/root/gói/nguồn C1,
revision, bằng chứng và plan tất định; kết quả cũ/chưa chắc chắn báo lỗi
và cần chọn mới, không thử lại mù. Chỉ đổi envelope góp ý riêng, không đổi
byte gói, tệp/buffer nguồn, checkpoint/nháp recovery hoặc dự án khác. Không lưu, neo lại,
biên dịch hay gọi mạng. Giữ điều kiện chặn chấp nhận đang sống và quyết định
được bảo vệ. Replay không đổi state báo rõ không đổi. C2 chỉ thêm nhập; D3 bên
dưới thêm luồng xuất riêng.

Test AccessKit headless chạy thao tác nhập Manage thật (chỉ thay kết quả hộp
chọn native tổng hợp), chọn chuỗi/liên kết/sao chép/liên kết ứng viên rõ ràng,
opt-in nguồn, Cancel/Escape, Confirm metadata, replay/xung đột giữ lại, nguồn
dirty không đổi, quyết định legacy được bảo vệ, gói/store/mẫu cũ/đổi dự án.
Test Unix thay store/parent riêng tổng hợp xác minh không dò mode raw hay đọc byte
thay thế trước hộp chọn, preview hoặc confirm. QA hộp chọn native,
filesystem/rename nền tảng, bàn phím/AT và DPI vẫn mở.

### R2-3D3 runtime xuất góp ý rõ ràng

Manage góp ý local versioned đã upgrade và sạch có **Xuất góp ý**. Trường tác giả
chưa lưu chặn thao tác (đường copy phòng thủ hiện có cũng giữ input tác giả nếu
thao tác cũ). Snapshot Manage versioned thực tế không clone nằm trong slot runtime
có generation suốt lựa chọn/picker; chuyển nó vào D2 thay vì mở thẩm quyền metadata
thứ hai. Guard project/epoch/revision và acceptance/lifecycle sống chỉ trong RAM,
không probe file mode chưa ghim thêm. Hủy, Escape, hủy picker, kết quả cũ hoặc đổi
project/session bỏ handle chính xác.

Chọn chuỗi có sẵn/mới (link mới rõ ràng) hoặc biên nhận issued để thử lại. Chọn từng
hàng xuất: hàng local chưa đăng ký không được bảo vệ có thể đăng ký rõ ràng với mọi
trả lời hiện tại, giữ ID local và tuple nguồn đã khẳng định. Hàng đã đăng ký chọn
rõ một bản nội dung đã giữ và từng ID/revision trả lời, mặc định không chọn; gồm
trả lời cha và D1 kiểm toàn đồ thị. Hàng chưa đăng ký được bảo vệ, hàng chuỗi khác,
hàng/trả lời đã xóa không đủ điều kiện phát hành mới. Hàng đã đăng ký được bảo vệ
có thể gửi phiên bản chia sẻ đã chọn, không gửi quyết định local. Không copy khác
chuỗi, chọn latest, hợp nhất trả lời, flatten hay bỏ phương án local ngầm. Trao đổi
trước tùy chọn là biên nhận đã biết được chọn trong chuỗi. Chỉ lấy mẫu path tham
chiếu đã chọn, mặc định không; đổi phiên bản bỏ opt-in lỗi thời. D2/C1 kiểm tuple
nguồn/dirty original đúng và kiểm lại mọi bằng chứng. Detached/lịch sử/không khả
dụng giữ nguyên; lấy mẫu không cấp quyền nguồn.

**Tên .json mới bên ngoài** do người dùng chọn được D2 kiểm bằng cùng snapshot thực
tế, ghim cha local có thật và tên chưa có; từ chối cây project/state riêng và tên
đã có/link/không an toàn. Preview hiện byte gói portable chính xác theo trang UTF-8
có cap, ID/lineage/dấu vân tay, path/version/quote/body/proposal/reply đã chọn và
trạng thái đã lưu/chưa lưu/lịch sử/detached/không khả dụng, ID được gán rõ và nhánh
core/reply/composition local bỏ qua có thứ tự. Liên kết/tombstone chỉ local giữ
local. Danh sách chuỗi/hàng/core/reply/path/biên nhận/phương án bỏ qua có cap và
phân trang, chi tiết cuộn, footer xác nhận riêng. Góp ý/path tương đối/trích dẫn/hash
đã chọn có thể riêng tư; không gửi tệp nguồn đầy đủ, root riêng, quyết định local,
recovery hay metadata tài khoản/tác giả/host. Người dùng tự chuyển tệp, không
mạng/send.

Confirm tiêu thụ preview D2 một lần và công bố/nạp lại biên nhận issued đã kiểm
trước thử công bố file độc quyền và đọc lại riêng. Metadata cũ/chưa chắc chắn dừng
trước tạo file và cần mở lại, không tự phát hành lại. Nếu biên nhận đã kiểm nhưng
tên cuối chưa công bố hoặc công bố chưa xác minh, báo rõ từng trạng thái, vị trí
chọn và path stage ứng viên để chẩn đoán (không phải quyền sở hữu). Không xóa/ghi
đè stage/tên cuối chưa chắc chắn. Thử lại rõ ràng nạp store versioned mới đã kiểm
và đúng biên nhận issued, chọn rõ tên ngoài hiện chưa tồn tại, hiện preview gói bất biến
và Confirm riêng: cùng ID/byte kể cả sửa/xóa local, không lấy mẫu nguồn. Retry cần
đích chưa có lúc confirm; tên gốc không bị giữ theo lịch sử nếu nay chưa có. Hai file
không phải giao dịch toàn cục; giữ giới hạn race tên nguồn D2 và platform native.
Không tự lưu/sửa nguồn, mutation recovery, build, dependency hay quyền mới.

Regression tối thiểu: lựa chọn AccessKit thật của Manage và picker seam, hủy/
confirm, chọn phiên bản core/reply rõ với nhánh bỏ qua và quyết định được bảo vệ,
hiện mẫu dirty chọn rõ/không đổi nguồn, no-clobber/private/project/store ghim cũ/
đích/đổi project, giữ biên nhận khi lỗi công bố ngoài tổng hợp và thử lại cùng ID
rõ ràng. QA native picker/bàn phím/AT, rename/đọc lại platform và DPI còn mở. Xuất
v1 mất dữ liệu có chủ đích từ state versioned và copy khác chuỗi vẫn là lựa chọn
riêng, không trong D3 hay fallback tự động. Mode v1 raw hiện có giữ guard riêng.

## 6. Giới hạn rõ ràng và threat check (gate triển khai)

Giới hạn ban đầu thận trọng, thực thi trước cấp phát/parse/commit và trên output mã hóa. Store/export hiện tối đa 512 KiB; giữ cap này cho JSON v2 di động và envelope local gồm receipt, dòng phiên bản và xung đột. Store legacy không vừa sau khi gán ID giữ nguyên. Tối đa 500 luồng riêng, 500 bộ ba phiên bản nguồn, 128 trả lời/luồng và 2.000 trả lời/gói; độ sâu cha hợp lệ ≤8. Đường dẫn ≤4 KiB UTF-8, ≤64 thành phần; mỗi body/quote/proposal/reply ≤12.000 Unicode scalar, body không trắng/quote không rỗng; offset số trong cap nguồn 8 MiB. Kiểm chuỗi/đồ thị trước đọc nguồn, giới hạn mỗi nguồn đã kiểm ≤8 MiB và tổng đọc so sánh ≤64 MiB, mỗi đường dẫn hiện tại được tham chiếu chỉ đọc một lần/mẫu. Không payload archive/đính kèm nguồn, cấu trúc lạ đệ quy hay diff vô hạn; preview có cap và báo không khả dụng/quá lớn rõ ràng (không diff/đếm rỗng giả). Tối đa 4.000 bản ghi revision (gồm xung đột), 1.024 receipt gửi/nhận gộp, 2.000 alias legacy/tombstone gộp, tất cả trong cap byte local. Hết chỗ từ chối cả kế hoạch, không prune xung đột chưa xem, receipt nhập lại hay góp ý người dùng; có thể xuất/chọn gói nhỏ hơn hoặc quyết định lưu trữ/dọn dẹp được duyệt rõ ràng sau. Không merge một phần “đến giới hạn”.

| Câu hỏi threat R2 | Hành vi bắt buộc / bằng chứng test tổng hợp |
|---|---|
| Input không tin cậy là gì? | JSON được chọn, ID/base/revision/cha, manifest nguồn và nhãn metadata, mảng legacy, đường dẫn, đề xuất văn bản, thay đổi tệp/cây nguồn/quyết định local. Từ chối khóa trùng/lạ, phiên bản sai, digest giả/tái dùng ID, trường hỏng, UTF-8/giới hạn sai và vòng/cha trả lời ngoài luồng. |
| Có thể thoát project/process/data không? | Từ chối traversal, tuyệt đối/UNC/ADS/gạch ngược/bí danh thiết bị, chuẩn hóa mơ hồ, đích ngoài chỉ mục và root thật khác cùng đường dẫn, symlink/reparse/FIFO, tệp quá lớn và đích state/export không an toàn. Test dùng dự án temp/tệp ngoài giả và thay root/cha/cuối; không đọc byte nguồn ngoài, không traversal filesystem từ đường dẫn nhập. |
| Có mất dữ liệu hay lộ bí mật không? | Giữ backup legacy chính xác/quyết định local, biến thể xung đột, liên kết cha/trả lời/trạng thái, không âm thầm prune receipt/tombstone; nhập gói giống hệt không thêm luồng/trả lời; trạng thái/trả lời phân nhánh, base sai thứ tự/chưa biết, nguồn đổi/xung đột dirty, phiên bản thiếu và quote lặp không ghi đè hoặc áp dụng. Preview xuất chỉ hiện trích dẫn/đề xuất/đường dẫn/fingerprint/trạng thái chưa lưu đã chọn, không bundle nguồn, root, ID local ngoài định danh trao đổi mờ, recovery hay thông tin đăng nhập; không tự lưu file/nguồn/biên dịch/mạng. |
| Test nào chứng minh? | Vector digest chuẩn (gồm đổi thứ tự JSON), v1/object/mảng trần/trả lời chuỗi/chỉ số và nhập lặp, migration backup/đọc-sau-ghi/lỗi giới hạn và quyết định local hỏng, ID trùng/cùng ID khác payload bị từ chối, update base trực tiếp so với phân nhánh/tiền nhiệm chưa biết, hợp trả lời khác ID/lồng nhau, tombstone local nhập lại, Pending/Accepted/Rejected bảo vệ trước trạng thái/trả lời nhập, nguồn đổi/kiểu newline/BOM/khoảng Unicode/quote lặp chồng lấn/xung đột dirty/recovery chờ, preview cũ store/root bị thay, lỗi ghi stage hoặc sync/đọc lại trước/sau commit, không đổi nguồn/dirty/recovery hay dự án khác; headless preview/Hủy/Xác nhận và bàn phím/AT, smoke Windows/macOS/Linux thật offline. |

**Quyết định phát hành:** thiết kế định dạng là R0; R2-1, R2-2, R2-3A, R2-3B1
và R2-3B2 cung cấp codec, store/plan/adapter local đã kiểm và runtime local opt-in.
C2 bật nhập rõ ràng và liên kết/sao chép legacy; D3 bật xuất portable v2 đã chọn
và retry receipt chính xác. QA vòng offline native, picker/AT/DPI/rename còn mở.
Copy khác chuỗi và xuất mất dữ liệu từ versioned sang v1 là lựa chọn riêng. Cần review độc lập,
full security gate thông thường, cargo-deny và human CODEOWNERS; mọi dependency/manifest,
primitive/pin mới, phạm vi sandbox/quyền hoặc mạng thêm là R3, cần phê duyệt người riêng.
Cạnh SHA-256/entropy được duyệt và merge qua PR R3 riêng; các đợt R2 này không đổi dependency.
