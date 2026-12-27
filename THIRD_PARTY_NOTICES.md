# Third-party notices

Kumo tái sử dụng các thành phần thiết kế và fixtures kiểm thử từ dự án ShadeTube (https://github.com/shadesofdeath/ShadeTube), giấy phép BSD-4-Clause:

- `assets/tokens/*.json`, `assets/themes/*.json`, `assets/icons/**`, `assets/fonts/**`, `assets/placeholders/**`
- fixtures kiểm thử trong `src-tauri/tests/fixtures/` (chép từ `tests/` của ShadeTube)
- cách đọc file dữ liệu tài khoản của Spotify (`src-tauri/src/spotify.rs`, viết lại bằng Rust theo `SpotifyExport.cpp` của ShadeTube)
- cách đăng nhập, đọc thư viện và đọc trang chủ Spotify (`src-tauri/src/spotify/`, viết lại bằng Rust theo `src/spotify` của ShadeTube 0.17)
- cách hỏi sách nghe nhiều và mới thêm của LibriVox trên archive.org (`src-tauri/src/spoken/archive.rs`, theo ShadeTube 0.17)
- cách lấy bản 256 kbps bằng phiên đăng nhập (`src-tauri/src/premium/`, viết lại bằng Rust theo `PremiumSession` và mô tả của ShadeTube)

This product includes software developed by shadesofdeath.

Giấy phép đầy đủ: [LICENSES/ShadeTube-BSD-4-Clause.txt](LICENSES/ShadeTube-BSD-4-Clause.txt).

Fonts Bricolage Grotesque và JetBrains Mono: SIL Open Font License 1.1 (xem `assets/fonts/OFL.txt`, trong bản cài là `LICENSES/Fonts-OFL-1.1.txt`). Bộ cài mang bản rút gọn của hai phông này, đổi tên thành Kumo Setup.

Engine audio native (ADR-0006):

- libopus (mã nguồn đóng gói trong crate `opusic-sys`), giấy phép BSD-3-Clause, Copyright Xiph.Org, Skype, Octasic, Jean-Marc Valin, Timothy B. Terriberry, CSIRO, Gregory Maxwell, Mark Borgerding, Erik de Castro Lopo.
- Symphonia, giấy phép MPL-2.0: https://github.com/pdeljanov/Symphonia

Phiên âm tiếng Nhật (#128):

- Lindera, giấy phép MIT: https://github.com/lindera/lindera
- Từ điển mecab-ipadic-2.7.0 (nhúng trong chương trình). Giấy phép đầy đủ: [LICENSES/IPADIC-NOTICE.txt](LICENSES/IPADIC-NOTICE.txt).
