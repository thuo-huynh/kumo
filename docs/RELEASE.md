# Phát hành và tự cập nhật

## Công cụ build trên Windows

Ngoài Rust và Node: **cmake** (Visual Studio Build Tools, mục "C++ CMake tools for Windows", hoặc cài riêng và thêm vào PATH) để build libopus cho engine native (ADR-0006).

## Làm một lần: tạo khoá ký

```powershell
npm.cmd run tauri signer generate -- -w $env:USERPROFILE\.tauri\kumo.key
```

Đặt mật khẩu khi được hỏi. `kumo.key` là khoá bí mật: không đưa lên repo, sao lưu riêng. Mất khoá thì bản đã cài không tự cập nhật được nữa. Nội dung `kumo.key.pub` dán vào `plugins.updater.pubkey` trong `src-tauri/tauri.conf.json`.

## Mỗi lần phát hành

1. Tăng `version` trong `src-tauri/tauri.conf.json`, commit.
2. Chạy:

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = "$env:USERPROFILE\.tauri\kumo.key"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = Read-Host "Mật khẩu khoá"
tools\release.ps1
```

Bản portable không tự cập nhật.
