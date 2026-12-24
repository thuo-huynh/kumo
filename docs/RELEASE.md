# Phát hành và tự cập nhật

## Công cụ build trên Windows

Ngoài Rust và Node: **cmake** (Visual Studio Build Tools, mục "C++ CMake tools for Windows", hoặc cài riêng và thêm vào PATH) để build libopus cho engine native (ADR-0006).

Rust từ 1.89 trở lên (`rustup update`). Lần build đầu tải từ điển tiếng Nhật (khoảng 10 MB) từ GitHub Releases của Lindera; từ điển được nhúng vào chương trình, làm file exe lớn thêm khoảng 45 MB.

## Làm một lần: tạo khoá ký

```powershell
npm.cmd run tauri signer generate -- -w $env:USERPROFILE\.tauri\kumo.key
```

Đặt mật khẩu khi được hỏi. `kumo.key` là khoá bí mật: không đưa lên repo, sao lưu riêng. Mất khoá thì bản đã cài không tự cập nhật được nữa. Nội dung `kumo.key.pub` dán vào `plugins.updater.pubkey` trong `src-tauri/tauri.conf.json`.

## Làm một lần: cho GitHub ký thay

GitHub Actions ([`release.yml`](../.github/workflows/release.yml)) build, ký và đăng bản mới. Để ký được, nó cần khoá và mật khẩu:

1. Trên GitHub, vào **Settings → Environments → New environment**, đặt tên `release`.
2. Ở **Deployment branches and tags**, chọn **Selected branches and tags** rồi thêm `main`. Nhờ vậy nhánh khác và pull request không lấy được khoá.
3. Trong thư mục repo trên máy có khoá, chạy hai lệnh sau. Lệnh thứ hai hỏi mật khẩu khoá:

```powershell
Get-Content -Raw $env:USERPROFILE\.tauri\kumo.key | gh secret set TAURI_SIGNING_PRIVATE_KEY --env release
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --env release
```

Phải tạo environment và giới hạn nhánh trước khi thêm khoá. Ai chiếm được tài khoản GitHub có quyền ghi vào `main` thì ký được bản cập nhật, nên hãy bật xác thực hai lớp.

## Mỗi lần phát hành

Tăng `version` trong `src-tauri/tauri.conf.json` và `src-tauri/Cargo.toml`, viết ghi chú ở `docs/releases/<version>.md`, merge vào `main`. GitHub chạy test, build từ đầu, ký rồi đăng lên Releases; người dùng nhận bản cập nhật ngay sau đó. Merge mà không tăng số phiên bản thì không đăng gì.

Nếu có bước lỗi thì chưa có gì được đăng. Mở lượt chạy trong tab **Actions**: lỗi nhất thời thì bấm **Re-run failed jobs**, còn lỗi trong code thì merge bản sửa vào `main`, GitHub sẽ thử lại cùng số phiên bản đó.

Bản portable không tự cập nhật.

## Phát hành từ máy mình

Dùng khi GitHub Actions không chạy được. Trên `main` mới nhất, build bộ cài và bản portable (khoảng 15 phút):

```powershell
powershell -ExecutionPolicy Bypass -File tools\build.ps1
```

Mở thử Kumo trong `src-tauri\target\release\publish`, rồi ký và đăng. Script hỏi mật khẩu khoá; sai mật khẩu thì dừng, không đăng gì:

```powershell
powershell -ExecutionPolicy Bypass -File tools\release.ps1
```
