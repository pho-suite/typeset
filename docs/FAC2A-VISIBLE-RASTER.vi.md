# FAC2a — Ưu tiên kết xuất trang đang xem (R2)

[English](FAC2A-VISIBLE-RASTER.en.md) · [Fast Auto Compile](FAST-AUTO-COMPILE.vi.md) · [Secure SDLC](SECURE-SDLC.vi.md)

## Phạm vi

Ưu tiên ảnh raster của PDF toàn tài liệu đã được chấp nhận. Một frame root thực sự hiển thị thu thập hình học vùng đọc và Presenter đồng bộ, rồi thay nhu cầu kết xuất giới hạn mới nhất. Pass root bị loại và pass đo kích thước child ẩn không tạo nhu cầu mới; giữ vô hiệu hóa vòng đời ngay lập tức hiện có. Trang ở tâm vùng đọc và Presenter có ưu tiên cao nhất; trang thực sự hiện trong vùng xem đứng trước các trang lân cận và thumbnail đang hiện. Tối đa 32 khóa được chọn (không quá 24 vị trí texture trang như cũ); cache 160 thumbnail và kênh hai kết quả vẫn được giới hạn. Khóa còn được yêu cầu liên tục giữ ticket cũ; bỏ/thay khóa thu hồi ticket, kể cả khi yêu cầu lại khóa giống hệt cũng có ticket mới. Texture trang đang xem đã có được bảo vệ khỏi việc bị loại bởi kết quả ít ưu tiên hơn.

Worker duy nhất hiện có kiểm tra load/clear/cancel đang chờ trước khi chọn ticket kế tiếp. Xác minh thế hệ PDF đã chấp nhận và ticket chính xác còn hiệu lực trước/sau kết xuất và trước khi tải ảnh hoặc ghi lỗi kết xuất thường. Raster lỗi thời đã hoàn tất có thể còn trong kênh kết quả giới hạn, nhưng không được tải lên, thu hồi ticket mới hoặc làm hỏng vùng xem mới. Một lời gọi renderer đang chạy có thể hoàn tất; đây là lựa chọn và loại kết quả hợp tác, không ngắt cưỡng bức bên trong backend PDF. Không bảo đảm thumbnail hoàn tất khi viewport liên tục thay đổi.

Giữ giới hạn cạnh/diện tích renderer hiện có và giới hạn texture thực của từng vùng yêu cầu (nhỏ nhất khi dùng chung khóa). Bác hình học không hợp lệ trước khi cấp phát qua renderer; kiểm tra lại kích thước, độ dài RGBA có kiểm tra số học và giới hạn vùng nhận trước khi tải. Lỗi kết xuất thường gắn với khóa lỗi đang được yêu cầu, không chặn toàn bộ giao diện. Ticket lỗi không kết xuất lại mỗi frame; nhu cầu mới sau khi vô hiệu hóa có chủ ý có thể thử lại.

Hợp đồng renderer đã ghim yêu cầu bỏ parser sau `BackendPanic`. Thu hồi thế hệ decoder đã chấp nhận đó, kể cả khi ticket lỗi thời trong cùng thế hệ; giữ các pixel đã chấp nhận còn có và hiển thị cảnh báo renderer đã dừng. Chỉ trong vùng xem đã dừng có cảnh báo này mới được kéo giãn raster cũ đúng trang, đúng màu, trong giới hạn vùng nhận khi fit/zoom khác; không yêu cầu raster mới. Giữ vô hiệu hóa hiện có khi chấp nhận mới, clear và đổi màu invert. Lỗi nghiêm trọng lỗi thời không thu hồi thế hệ khác. Nút Thử lại bản xem trước PDF hiện có dùng luồng tải file đã kiểm tra khi công bố PDF không bị đánh dấu không xác minh được và không đang tải. Không tự động fallback hay tải lại. Việc chấp nhận PDF mới đã xác minh xóa trạng thái renderer dừng. Lỗi kết xuất không tự thu hồi quyền file/PDF đã lưu/F01 độc lập.

## Kiểm tra mối đe dọa

1. **Input:** decoder PDF đã kiểm tra, hình học vùng xem và giới hạn GPU, việc đang chờ, kết quả raster lỗi thời/không hợp lệ và lỗi backend.
2. **Ranh giới:** đúng thế hệ đã chấp nhận và ticket còn hiệu lực không tái sử dụng, giới hạn queue/cache, kiểm tra hình học/byte renderer và texture. Giữ nguyên kiểm tra tải và quyền file đã chấp nhận.
3. **Mất/rò dữ liệu:** pixel cũ tách biệt với quyền text/link/selection/annotation/SyncTeX/export hiện tại; raster không hợp lệ không thể đổi quyền file, sửa source hay khôi phục nhu cầu đã thu hồi. Không thêm dependency, provider, backend, quyền, cache trên đĩa hay mạng.
4. **Bằng chứng:** hình học nhiều trang tổng hợp thực và phản hồi raster worker thực giới hạn; barrier chọn ticket/ABA/hoàn tất lỗi thời, ưu tiên control mới nhất, frame Presenter/vùng đọc/ẩn, thu hồi decoder và phục hồi đã kiểm tra có chủ ý, giới hạn và hồi quy FAC1a/Presenter/tương tác PDF hiện có.

## Bằng chứng và giới hạn

Baseline chẩn đoán chỉ test `5697b7be3407adea1a21124d8b03ce934f1ec669` trên main sau FAC1a `8d1eec518a4501d6b49909e2bdb9dbd793c2d76a`: lượt Linux tổng hợp cô lập biên dịch test thành công, chạy năm test, raw 101, một ca raster hiện tại đạt, bốn lỗi đúng assertion cuối, không bỏ qua. Quan sát queue thumbnail và vùng lân cận ngoài màn hình đứng trước trang đang xem; raster zoom lỗi thời cùng thế hệ thực sự được tải lên và lỗi vượt giới hạn đầu ra thật từ zoom cũ làm hỏng vùng xem mới. Không quan sát gọi compiler TeX/Typst đã biết trong lượt chẩn đoán giới hạn này. Đây là lỗi baseline đã đo, không phải bằng chứng bản sửa hay tăng tốc.

Bản sửa cần gate focused chính xác và security gate đầy đủ không thay đổi, review độc lập và CI chính thức. Test dùng renderer/hình học tổng hợp thực, không chứng minh desktop/DPI native, PDF tương đương toàn tài liệu hay benchmark hiệu năng. Vẫn tải PDF và trích toàn bộ text trước khi chấp nhận. Không tái sử dụng raster khác thế hệ/trang thay đổi, cache đĩa, tăng tốc compiler/autosave, biên dịch một phần, đổi backend hoặc dependency. FAC2b giữ cache đúng scale trong cùng thế hệ và mọi bằng chứng tái sử dụng mạnh hơn, FAC1b/3–5, ma trận 100/200/300 trang và nghiệm thu native vẫn riêng.
