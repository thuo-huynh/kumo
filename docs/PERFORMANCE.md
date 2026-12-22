# Đo hiệu năng và smoke checklist (ADR-0004)

Chưa đo trên Windows. Môi trường dựng M1 là Linux không có âm thanh, nên các số dưới đây để trống thay vì ước lượng.

## Số đo (Windows, bản release)

| Chỉ số | Kết quả |
| --- | --- |
| RAM private khi idle | chưa đo |
| Thời gian tới khi tương tác được | chưa đo |
| CPU khi idle | chưa đo |
| CPU khi đang phát | chưa đo |
| CPU khi ẩn cửa sổ | chưa đo |

## Smoke checklist (chạy tay trong cửa sổ Tauri)

- [ ] Home hiện shelf thật; mở được Album, Artist, Catalog playlist.
- [ ] Phát được audio thật; seek, Next / Previous, Shuffle, Repeat off / all / one.
- [ ] Like, tạo Library playlist, lưu Album, theo dõi Artist; tắt mở lại app vẫn còn.
- [ ] Đổi ngôn ngữ, Theme, Accent; tắt mở lại app vẫn giữ.
- [ ] Ẩn cửa sổ khi đang phát rồi hiện lại: tiến độ đúng.
