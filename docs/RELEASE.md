# Phát hành và tự cập nhật

## Công cụ build trên Windows

Ngoài Rust và Node: **cmake** (Visual Studio Build Tools, mục "C++ CMake tools for Windows", hoặc cài riêng và thêm vào PATH) để build libopus cho engine native (ADR-0006).

Rust từ 1.89 trở lên (`rustup update`). Lần build đầu tải từ điển tiếng Nhật (khoảng 10 MB) từ GitHub Releases của Lindera; từ điển được nhúng vào chương trình, làm file exe lớn thêm khoảng 45 MB.

## Làm một lần: tạo khoá ký

```powershell
npm.cmd run tauri signer generate -- -w $env:USERPROFILE\.tauri\kumo.key
```

Đặt mật khẩu khi được hỏi. `kumo.key` là khoá bí mật: không đưa lên repo, sao lưu riêng. Mất khoá thì bản đã cài không tự cập nhật được nữa. Nội dung `kumo.key.pub` dán vào `plugins.updater.pubkey` trong `src-tauri/tauri.conf.json`.

## Mỗi lần phát hành

1. Tăng `version` trong `src-tauri/tauri.conf.json`, viết ghi chú ở `docs/releases/<version>.md`, merge vào `main`.
2. Trên `main` mới nhất, build bộ cài và bản portable (khoảng 15 phút):

```powershell
powershell -ExecutionPolicy Bypass -File tools\build.ps1
```

3. Mở thử Kumo trong `src-tauri\target\release\publish`.
4. Ký và đăng lên GitHub Releases. Script hỏi mật khẩu khoá; sai mật khẩu thì dừng, không đăng gì:

```powershell
powershell -ExecutionPolicy Bypass -File tools\release.ps1
```

Bản portable không tự cập nhật.
