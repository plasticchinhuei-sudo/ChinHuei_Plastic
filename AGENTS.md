# Quy Tắc Dự Án ChinHuei_Plastic

## Quy Tắc Tự Động Đồng Bộ App Sau Khi Xong Việc (Bắt buộc)
Sau mỗi lần hoàn thành sửa mã Rust trong `F:\ChinHuei_Plastic\rust` (kể cả khi người dùng chưa nói `"kết thúc công việc"`):

1. **Cưỡng bức tắt app nếu đang mở:** Chạy `Stop-Process -Name 'ChinHuei_Door_Studio' -Force -ErrorAction SilentlyContinue` trước khi ghi đè file `.exe` (tránh khóa file dù đang chạy bản `dist\` hay bản cài đặt `%LOCALAPPDATA%\Programs\...`).
2. **Tự động đồng bộ bản release:** Chạy `powershell -ExecutionPolicy Bypass -File "F:\ChinHuei_Plastic\sync_desktop_app.ps1"`.
3. **Kiểm chứng khớp byte:** Xác nhận `dist\ChinHuei_Door_Studio.exe` và `%LOCALAPPDATA%\Programs\ChinHuei_Door_Studio\ChinHuei_Door_Studio.exe` cùng tồn tại, vừa được cập nhật và khớp kích thước byte 100%.

## Quy Tắc Kết Thúc Công Việc (Bắt buộc dọn dẹp giữ <= 1 GB)
Khi người dùng yêu cầu kết thúc công việc (`"kết thúc công việc"`, `"ok xong"`, `"xong tạm thời"`):

1. **Đồng bộ app chuẩn (nếu có sửa Rust):** Chạy `cargo test --workspace` tại `F:\ChinHuei_Plastic\rust` và chạy `powershell -ExecutionPolicy Bypass -File "F:\ChinHuei_Plastic\sync_desktop_app.ps1"` trước khi dọn.
2. **Dọn dẹp tự động `<= 1 GB`:** Chạy `powershell -ExecutionPolicy Bypass -File "F:\ChinHuei_Plastic\cleanup_workspace.ps1"` (tự chạy `cargo clean` xóa `rust\target`, xóa `.wrangler` và `*.tmp`/`*.bak`/`*.orig`; nếu vẫn vượt `1.0 GB` tự dọn thêm `node_modules`).
3. **Bảo toàn tuyệt đối:** Không bao giờ xóa mã nguồn, `dist\ChinHuei_Door_Studio.exe`, `dist\ChinHuei_Door_Studio_Setup.exe`, `.git`, `.env`, hay tài liệu gốc (`Catalogue Option 02.pdf`, `ĐƠN HÀNG CỬA COMPOSITE.xlsx`).
4. **Kiểm chứng cuối:** Xác nhận `dist\ChinHuei_Door_Studio.exe` và `%LOCALAPPDATA%\Programs\ChinHuei_Door_Studio\ChinHuei_Door_Studio.exe` còn nguyên vẹn khớp kích thước byte, kèm dung lượng tổng sau khi dọn (`<= 1 GB`).
