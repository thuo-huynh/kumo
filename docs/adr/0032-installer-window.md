# Cửa sổ của bộ cài vẽ bằng một plugin NSIS nhỏ viết bằng Rust

**Status**: accepted

## Bối cảnh

Bộ cài phải trông như Kumo và theo Theme đang dùng (issue #197), nhưng vẫn là NSIS do Tauri đóng gói để tự cập nhật, chữ ký và cách phát hành giữ nguyên. Có hai cách vẽ:

1. Chỉ dùng NSIS với API của Windows (plugin System có sẵn).
2. Thêm một plugin nhỏ viết bằng Rust.

## Quyết định

Chọn cách 2: `src-tauri/installer/ui` (`kumo_ui.dll`, 32-bit). NSIS vẫn làm mọi việc; plugin phủ lên hộp thoại của NSIS một cửa sổ con và hiện từng màn. Mẫu `src-tauri/installer/installer.nsi` nói màn nào có gì (`screen`, `folder`, `check`, `button`, `ask`), không biết cách vẽ.

- Mọi nút, ô chọn và thanh tiến trình là control thật của Windows, plugin chỉ vẽ lại bề mặt. Nhờ vậy Tab, Enter, Esc và trình đọc màn hình chạy như bình thường.
- Màu đọc từ `installer-theme.ini` mà app ghi cạnh `settings.json`. App tính sẵn màu nên bộ cài không biết gì về Theme. Thiếu file, thiếu màu hoặc chữ khó đọc thì dùng Volt hoặc Giấy theo Windows.
- Phông là bản cắt gọn, cố định độ đậm của phông trong app (`tools/gen_installer_fonts.py`), nằm trong plugin và chỉ nạp cho tiến trình đó.
- NSIS không hoàn tác được việc nó đã bỏ dở, nên "Thử lại" ở màn lỗi là chạy lại bộ cài từ đầu.

## Vì sao không chỉ dùng NSIS

- Nút của NSIS tô màu được nhưng không bo góc, không có vòng focus của Kumo. Vẽ lại chúng cần nhận thông điệp vẽ của Windows, mà script NSIS không nhận được.
- Chữ trên nền có ánh màu: nhãn của Windows có nền một màu, đặt lên ánh màu thành ô vuông.
- Ánh màu và logo phải là ảnh dựng sẵn cho từng Theme và từng cỡ màn hình, nên không theo được Theme tự tạo.

## Hệ quả

- Bộ cài lớn thêm khoảng 0,3 MB: bộ cài với một chương trình giả nặng 516 KB trên Windows, mẫu cũ của Tauri khoảng 290 KB. Plugin nằm trong cả bộ cài lẫn trình gỡ cài đặt.
- Build trên Windows cần thêm target `i686-pc-windows-msvc`.
- Mẫu `.nsi` là của Kumo, nên nâng Tauri phải so lại (docs/RELEASE.md). Phần Kumo không dùng đã bỏ khỏi mẫu; nếu cấu hình bật lại (deep link, liên kết file, chương trình kèm theo) thì build dừng.
- Mỗi pull request cài, cập nhật và gỡ một Kumo giả trên Windows của GitHub (`tools/try-installer.ps1`), và chụp lại các màn.
- Plugin chưa ký mã, giống chính bộ cài.

## Cần kiểm trên Windows

- [x] Windows Defender không báo gì với bộ cài (24/12/2026, bản build chưa ký, máy của chủ repo).
- [ ] Danh sách ở issue #205.
