# Hệ thống thiết kế Night-sky kế thừa ShadeTube

Thay vì thiết kế lại từ đầu, Kumo lấy token, theme, bộ icon outline (99 icon × 6 grid), font (Bricolage Grotesque + JetBrains Mono) và ngôn ngữ thị giác của ShadeTube làm nền, rồi đổi nhận diện sang palette Night-sky: neutrals xanh đen lạnh (base `#0B0E12`, raised `#13171D`, overlay `#1C222B`) và Accent Sky `#7CD4FF`. Logo và app icon là mới hoàn toàn ("mây + sóng âm"), không dùng logo ShadeTube.

**Status**: superseded by ADR-0029 (phần màu và bố cục; font, icon và hình logo vẫn theo ADR này)

**Considered Options**
- Giữ nguyên warm-black + Volt lime `#DDFF47` của ShadeTube: mất bản sắc riêng.
- Chỉ đổi Accent, giữ neutrals ấm: ít đồng bộ với chủ đề "mây".
- Thiết kế mới hoàn toàn: tốn công, mất tính nhất quán đã được đặc tả tới từng px.

**Consequences**
- Token lấy từ `assets/tokens/*.json` của ShadeTube (BSD-4-Clause): phải giữ LICENSE + THIRD_PARTY_NOTICES khi phát hành.
- Design gốc `ShadeTube-Design/` không có trong repo ShadeTube; chi tiết màn hình suy ra từ token + `docs/DEVELOPMENT.md`.
- Phần "web polish" (blur nhỏ, motion, Radix, virtual list) thay cho các cơ chế vẽ tay của Direct2D.
