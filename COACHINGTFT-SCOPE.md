# Đối chiếu chức năng CoachingTFT

Phạm vi dưới đây dựa trên các trang công khai của CoachingTFT. Tính năng hiện có được đối chiếu với source của TFT Overlay VN. Các cột mô tả trạng thái triển khai, chưa xác nhận trải nghiệm của bản Windows trong trận thật.

Phạm vi đã chốt là tool Windows cá nhân. Web, Android, tài khoản dịch vụ, hội viên, đặt lịch HLV và thanh toán không thuộc bản này.

| Chức năng công bố | Trạng thái trong dự án |
|---|---|
| Đội hình theo patch, ghim bài, đội hình đầu/cuối, vị trí, trang bị, Lõi và hướng dẫn theo vòng | Có theo dữ liệu bundle và Sync cùng set. Cần rà độ đầy đủ của bản dịch, các mốc giữa trận và cập nhật qua set mới. |
| Lọc AD/AP, Fast 8/9, Reroll, tier và tìm đội hình | Có tier, Fast 8/9, Reroll và tìm kiếm. Thiếu bộ lọc AD/AP có nguồn phân loại rõ. |
| Copy Team Code vào Team Planner | Có nút và kiểm tra mã theo dataset. Cần thử dán vào client TFT hiện tại. |
| Tier list tướng, đồ và Lõi, tra kỹ năng, tộc/hệ, mở khóa | Có tab Tra cứu tướng, mốc tộc/hệ và lõi theo dữ liệu của bản vá. Tướng hiện giá, tộc/hệ và điều kiện mở khóa nếu có; lõi hiện tier theo nguồn. Chưa có tier riêng cho tướng/đồ hoặc mô tả kỹ năng đầy đủ. |
| Gợi ý xoay bài theo đồ, Lõi và tướng đầu trận | Có luồng nhập tay từ tướng, đồ đã ghép và Lõi. Kết quả ghi rõ từng điểm khớp và cho ghim bài. Công thức từ mảnh đồ nằm trong tab Ghép đồ. |
| Tự dựng và lưu bàn cờ | Có tab dựng bàn 7×4, đổi vị trí, chỉnh cấp sao và trang bị, lưu nhiều bàn theo set và xuất Team Code. Cần thử clipboard, lưu lại sau khi đóng app và nhập mã trên Windows. |
| Overlay Windows, nội dung tham khảo trong trận và tùy chọn từng phần | Có kiến trúc 2 cửa sổ (Spatial HUD neo trực tiếp 3 Lõi, 5 ô Shop, Ghost Hex bàn cờ + thanh Hextech Dock/Drawer có icon DataDragon), Hybrid CV+OCR đọc 28 ô bàn cờ/9 ô hàng chờ/cột Tộc Hệ/khung Soi tướng, phím tắt và cài đặt ẩn/hiện lưu trên máy. Cần kiểm chứng tọa độ DPI thực tế, click-through và hành vi với Vanguard trên Windows. |
| Ghi hình theo yêu cầu, quản lý video local, tùy chọn micro | Chưa có. |
| Phân tích trận cục bộ, phân tích trực tuyến và chat AI theo yêu cầu | Chưa có. Chế độ trực tuyến cần xác định dịch vụ, nơi xử lý và consent. Phân tích sau trận cần dữ liệu trận hoặc bản ghi. |
| Web guides, nội dung học và cộng đồng | Chưa có web app riêng hoặc quy trình biên tập. |
| Android có bong bóng nổi | Chưa có dự án Android hoặc luồng cấp quyền overlay. |
| Đăng nhập, liên kết Riot ID, hồ sơ, rank và lịch sử | Chưa có backend tài khoản. Cần cấu hình Riot và nguồn dữ liệu phù hợp. |
| Hội viên, hạn mức, số dư, thanh toán, HLV thật và đặt lịch coaching | Chưa có. Cần nhà cung cấp thanh toán, đội HLV và quy trình vận hành của dự án. |
| Phân phối Windows độc lập, Store, Overwolf và cơ chế cập nhật | Có script Portable/Setup và workflow Windows. Chưa có artifact xác minh, kênh Store/Overwolf hay luồng cập nhật app. |

Thiết kế của dự án có thể cung cấp chức năng tương đương với nhận diện riêng. Những nội dung chi tiết chỉ dành cho hội viên chưa đủ bằng chứng để kiểm kê. Gợi ý trong trận cần đối chiếu chính sách TFT của Riot, bao gồm phân biệt hướng dẫn soạn trước với chỉ dẫn động dựa trên trạng thái hiện tại.

Tài liệu đối chiếu [trang chủ](https://coachingtft.vn/), [trang tải app](https://coachingtft.vn/tai-app), [Coaching](https://coachingtft.vn/coaching), [điều khoản dịch vụ](https://coachingtft.vn/dieu-khoan-su-dung), [chính sách TFT](https://developer.riotgames.com/docs/tft#general-teamfight-tactics-policy).
