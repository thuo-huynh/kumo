# Đóng góp cho Kumo

[English below](#contributing-to-kumo)

Cảm ơn bạn đã muốn góp sức. Bạn viết issue và pull request bằng tiếng Việt hay tiếng Anh đều được.

## Báo lỗi và đề xuất tính năng

- Tìm trong [Issues](https://github.com/thuo-huynh/kumo/issues?q=is%3Aissue) trước, kể cả issue đã đóng. Nếu đã có, hãy bổ sung vào đó.
- Chưa có thì [mở issue mới](https://github.com/thuo-huynh/kumo/issues/new/choose) theo mẫu.
- **Lỗi bảo mật: đừng mở issue công khai.** Làm theo [`SECURITY.md`](SECURITY.md).

## Trước khi viết code

- Sửa lỗi nhỏ, lỗi chính tả, bản dịch: cứ gửi pull request.
- Tính năng mới, đổi giao diện, thêm thư viện hoặc đổi kiến trúc: mở issue và chờ thống nhất đã, để bạn không mất công làm thứ sẽ không được merge.
- Muốn làm một issue đang mở: bình luận vào đó trước, vì có thể đã có người đang làm.

## Build và chạy

Kumo chạy trên Windows 10 và 11. Cần Node.js LTS (22.22.2 hoặc 24.15 trở lên), Rust 1.89 trở lên và Visual Studio Build Tools kèm C++ và CMake.

```powershell
npm ci
npm run tauri dev
```

Chi tiết về công cụ build ở [`docs/RELEASE.md`](docs/RELEASE.md). Phần giao diện (`src/`) kiểm tra được trên mọi hệ điều hành.

## Kiểm tra trước khi gửi

Mọi pull request đều phải qua các lệnh dưới đây. GitHub cũng tự chạy chúng.

```powershell
# Giao diện
npm run typecheck
npm test
npm run build

# Phần Rust, chạy sau npm run build vì cần thư mục dist
cd src-tauri
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

GitHub chạy phần Rust bằng bản 1.97.0. Bản mới hơn có thể báo thêm cảnh báo Clippy ở chỗ bạn không sửa. Khi đó, cài bản này bằng `rustup toolchain install 1.97.0 --component clippy,rustfmt` rồi chạy `cargo +1.97.0 clippy --locked --all-targets -- -D warnings`.

Test gọi dịch vụ thật (`src-tauri/tests/live.rs`) mặc định bị bỏ qua. Nếu bạn sửa phần lấy dữ liệu từ YouTube hoặc LRCLIB, hãy tự chạy test liên quan: `cargo test --test live -- --ignored --nocapture <tên test>`.

## Quy ước

- Dùng đúng từ trong [`GLOSSARY.md`](GLOSSARY.md), và đọc [`docs/adr/`](docs/adr/) của phần bạn sửa. Nếu thay đổi trái với một ADR, hãy nói rõ trong pull request.
- Chữ hiện trên giao diện phải có cả tiếng Việt và tiếng Anh, trong `src/lib/i18n*.ts`.
- Sửa lỗi hoặc thêm hành vi mới thì kèm test.
- Không đưa lên repo lời bài hát thật, nhạc có bản quyền, cookie, token hay thư viện cá nhân, kể cả trong dữ liệu test.
- Thêm thư viện, font hoặc mã của người khác thì kiểm tra giấy phép và cập nhật [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) khi cần.

## Pull request

1. Fork repo và tạo nhánh từ `main`.
2. Mỗi pull request chỉ làm một việc. Điền theo mẫu, kèm ảnh trước và sau nếu đổi giao diện.
3. Ghi rõ bạn đã thử trên Windows chưa. Chưa thử cũng được, miễn là nói rõ.

Người duy trì repo quyết định merge. Khi gửi đóng góp, bạn đồng ý phát hành phần đó theo giấy phép [MIT](LICENSE) của Kumo.

---

# Contributing to Kumo

Thank you for wanting to help. Issues and pull requests are welcome in Vietnamese or English.

## Reporting bugs and suggesting features

- Search the [Issues](https://github.com/thuo-huynh/kumo/issues?q=is%3Aissue) first, closed ones included. If yours is there, add to it.
- Otherwise [open a new issue](https://github.com/thuo-huynh/kumo/issues/new/choose) with one of the forms.
- **Security problems: do not open a public issue.** Follow [`SECURITY.md`](SECURITY.md).

## Before you write code

- Small fixes, typos, translations: just send a pull request.
- New features, interface changes, new dependencies or changes of architecture: open an issue and wait until we agree, so you don't spend time on something that won't be merged.
- To work on an open issue, comment on it first: someone may already be on it.

## Building and running

Kumo runs on Windows 10 and 11. You need Node.js LTS (22.22.2, or 24.15 or later), Rust 1.89 or later, and the Visual Studio Build Tools with C++ and CMake.

```powershell
npm ci
npm run tauri dev
```

[`docs/RELEASE.md`](docs/RELEASE.md) (in Vietnamese) says more about the build tools. The interface (`src/`) can be checked on any operating system.

## Checks before you send it

Every pull request has to pass these commands. GitHub runs them too.

```powershell
# Interface
npm run typecheck
npm test
npm run build

# Rust, after npm run build because it needs the dist folder
cd src-tauri
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

GitHub runs the Rust checks with version 1.97.0. A newer one may show more Clippy warnings in code you did not touch. If so, install this one with `rustup toolchain install 1.97.0 --component clippy,rustfmt` and run `cargo +1.97.0 clippy --locked --all-targets -- -D warnings`.

The tests that call real services (`src-tauri/tests/live.rs`) are skipped by default. If you change how Kumo reads YouTube or LRCLIB, run the test for that part yourself: `cargo test --test live -- --ignored --nocapture <test name>`.

## Conventions

- Use the words in [`GLOSSARY.md`](GLOSSARY.md), and read the [`docs/adr/`](docs/adr/) entries for the part you change (both in Vietnamese). If your change goes against an ADR, say so in the pull request.
- Text shown in the interface needs both Vietnamese and English, in `src/lib/i18n*.ts`.
- Bug fixes and new behaviour come with tests.
- Never commit real song lyrics, copyrighted music, cookies, tokens or personal libraries, not even as test data.
- When you add a library, a font or someone else's code, check its license and update [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) where needed.

## Pull requests

1. Fork the repository and branch from `main`.
2. One pull request does one thing. Fill in the template, with before and after pictures if the interface changes.
3. Say whether you tried it on Windows. Not having tried is fine, as long as you say so.

The maintainer decides what is merged. By contributing you agree to release your work under Kumo's [MIT](LICENSE) license.
