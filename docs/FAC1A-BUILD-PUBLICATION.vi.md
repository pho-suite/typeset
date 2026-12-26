# FAC1a — Session sở hữu việc công bố kết quả biên dịch (R2)

[English](FAC1A-BUILD-PUBLICATION.en.md) · [Fast Auto Compile](FAST-AUTO-COMPILE.vi.md) · [Secure SDLC](SECURE-SDLC.vi.md)

## Phạm vi

FAC1a làm đúng vòng đời yêu cầu trong một Session, không phải chứng minh đầy đủ input đã lưu hay tăng tốc compiler. Giữ nguyên một job chạy và một yêu cầu chờ mới nhất có thể thay thế, luồng Compile/Stop đáng tin cậy hiện có, lựa chọn backend/toolchain, Compile thủ công rõ ràng, các chốt dirty/recovery/reference/A5 và debounce autosave 1,5 giây.

Plan đã yêu cầu và không đổi gắn với ID không tái sử dụng và đúng lần mở dự án (kể cả mở lại), root/main cùng đường dẫn output được kiểm tra. Lúc spawn đang có thẩm quyền có thể tạo thư mục output còn thiếu đã kiểm tra; yêu cầu bị thu hồi không được công bố artifact chuẩn mới. Worker external và retex chỉ chuyển đường dẫn artifact do sản phẩm quản lý vào vùng staging ngoài mới thuộc quyền sở hữu riêng của lượt chạy. Giữ nguyên staging trong mới của external, cách gọi compiler và cleanup của staging trong. Không đổi standalone build::run, CLI, FAC0 hay kết xuất template thành cơ chế công bố do Session sở hữu.

Worker hoàn tất sẽ seal danh tính artifact thực tế đã biết và phân tích SyncTeX từ file riêng đang giữ handle ngay trên worker. Chỉ lần poll của Session hiện tại được công bố sau khi xác minh đúng yêu cầu đang có thẩm quyền, dự án/root/main/thư mục cha, staging và receipt đích chuẩn. Stop, yêu cầu bị thay thế, chuyển/mở lại dự án và drop Session loại candidate chưa công bố cùng tiến độ cũ. Commit hợp lệ đã chấp nhận trước Stop vẫn hợp lệ. Lượt compiler hiện tại thất bại có thể công bố log chẩn đoán của chính nó, không công bố PDF/SyncTeX; SyncTeX thiếu/hỏng không mang index cũ sang PDF mới.

Công bố sidecar đã kiểm tra trước, PDF cuối cùng; sau đó kiểm tra lại toàn bộ receipt đã di chuyển bằng metadata hậu rename mới và receipt PDF/SyncTeX trước đó còn giữ trước khi áp dụng thành công. Phát hiện root/thư mục cha/PDF/SyncTeX chuẩn trước đó không khớp, hoặc công bố một phần không xác minh được, làm mất thẩm quyền artifact hiện tại cho đến lần công bố thành công đã xác minh hoặc lần mở dự án mới. Xóa thẩm quyền SyncTeX/symbol phía engine và chặn UI load đang chờ, export/sync/analysis/annotation/Presenter hiện tại coi byte chưa xác minh là Current. Pixel trước đã chấp nhận vẫn có thể hiển thị khi đánh dấu rõ là cũ; kết quả kiểm tra source và bản nháp người dùng vẫn tách biệt với kết quả kiểm tra PDF trước. Compile lỗi thông thường/staging riêng lỗi mà PDF/SyncTeX cũ vẫn được xác minh không tự động thành lỗi công bố một phần.

Cleanup staging ngoài chỉ kiểm tra số entry dự kiến có giới hạn, unlink artifact regular thuộc quyền sở hữu đã kiểm tra và chỉ xóa staging rỗng đã kiểm tra; giữ lại staging không biết, chưa hoàn chỉnh hoặc không khớp danh tính. Không quét staging bên cạnh hay xóa cache.

## Threat check

1. **Input:** source/tùy chọn dự án/backend, file output và metadata compiler, kết quả/tiến độ đang chờ hoặc lỗi thời, thay thế đường dẫn và công bố chưa hoàn tất.
2. **Biên:** từ chối root/main/lần mở/owner sai, artifact không regular hoặc phát hiện receipt artifact/thư mục cha/staging/đích bị thay, gồm alias và hardlink đã xác lập khi nền tảng hỗ trợ. Tạo độc quyền nếu đích dự kiến chưa có; thay thế đã kiểm tra và đối chiếu receipt tức thì/cuối lượt. Output worker vẫn riêng cho đến poll của owner.
3. **Mất/rò dữ liệu:** tránh worker bị thu hồi ghi đè PDF/log/BLG/SyncTeX chuẩn trước; giữ byte trước đã xác minh khi có thể, báo lỗi rõ và thu hồi thẩm quyền nếu công bố một phần/chưa xác minh. Không bao giờ xóa cây staging không biết. Không thêm dependency, provider, backend, mạng, sửa source hay quyền.
4. **Bằng chứng:** fixture synthetic thực sự đi qua external worker→Session (PDF/log/BLG marker cố định, SyncTeX gzip hợp lệ) và candidate retex có kiểu, gồm tiến độ hiện tại/cũ, hoàn tất đang chờ trước Stop/drop/chuyển/mở lại, owner chờ mới nhất, đổi receipt và lỗi một phần trước/sau PDF cuối, SyncTeX thiếu/hỏng và kiểm thử UI thu hồi thẩm quyền cũ.

## Bằng chứng và giới hạn

Baseline chẩn đoán lịch sử: commit chỉ test `9c4736443c8253cff92a6194eee314d249559a77` trên main A5 thực tế `f6d4ac860b96125a03accc73a05c3156d8b88c15` trước Presenter #113. Lượt Linux cô lập offline chỉ fixture giả thoát 101 sau khi build test thành công: chạy 11, 2 ca dương đạt, 9 lỗi đúng các oracle dự kiến, 0 ignored. Sáu lỗi byte cho thấy cả bốn output chuẩn bị ghi đè trước khi owner chấp nhận/thu hồi (gồm gzip trang1→trang2); ba lỗi cho thấy tiến độ cũ thay vì không có tiến độ. Patch test được rebase đồng nhất theo byte trên main đã merge Presenter `d9c521e9ebe6fc3b8c78b8d55fe7ae1beab13bcc`. Đây là regression baseline đã đo, **không phải** kết quả xác minh bản sửa.

Bản sửa cần kết quả regression tập trung đúng integrated head, full security gate không đổi, reviewer độc lập và CI chính thức. Fixture marker PDF/SyncTeX synthetic không phải bằng chứng compiler thật, desktop native, tương đương renderer, tài liệu dài hoặc hiệu năng.

Đây không phải sandbox chống đua cho script compiler đáng tin cậy tùy ý, chứng minh source/phụ thuộc bằng mật mã, compare-and-swap với thay đổi filesystem không hợp tác cùng UID bất kỳ, lease ghi liên tiến trình, giao dịch nguyên tử nhiều file hay rollback khi crash. Nếu kiểm tra cuối phát hiện không khớp, PDF mới có thể đã ở đĩa nhưng không được chấp nhận là hiện tại. Staging riêng có thể được giữ lại có chủ đích nếu không xác minh được danh tính hoặc nội dung. Cơ chế lấy mẫu freshness F01 vẫn cho phép Compile thủ công khi không có bằng chứng, không gắn Current. FAC1b thế hệ input đã lưu/loại trùng (kể cả lưu mà không có yêu cầu mới), FAC2–FAC5, ma trận 100/200/300 trang, ngân sách benchmark và nghiệm thu native là phần riêng. Revert phần này sẽ mở lại lỗi Session đã quan sát; không âm thầm fallback để worker ghi output chuẩn.
