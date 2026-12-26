# Jam qua broker MQTT công cộng HiveMQ, mã hoá đầu cuối

Jam cần chuyển tin giữa các máy ở mạng khác nhau mà Kumo không có máy chủ và không có tài khoản. Chọn **MQTT qua broker công cộng `broker.hivemq.com`, cổng 8883 (TLS)**, do HiveMQ GmbH vận hành. Chỉ kết nối khi người dùng tạo hoặc vào phòng.

**Mã hoá**

- Mã mời (`KJ1-…`, hoặc link `kumo://jam/KJ1-…`) chứa khoá phòng ngẫu nhiên 256 bit và khoá công khai Ed25519 của host. Mã không bao giờ đi qua broker. Nếu host bật "Cho vào Jam từ Discord", mã đi qua Discord (ADR-0033).
- Từ khoá phòng, HKDF-SHA256 sinh ra tên topic và hai khoá ChaCha20-Poly1305 (khách → host, host → khách). Broker chỉ thấy topic ngẫu nhiên và byte đã mã hoá.
- Tin của host còn được ký, nên khách (cũng có khoá phòng) không giả làm host được.
- Mỗi người gửi đánh số tin; tin cũ hoặc lặp lại bị bỏ. Không publish retained.
- Quyền của khách (chỉ nghe / thêm vào Queue / cả Play next), giới hạn 30 lượt thêm mỗi phút và việc kiểm tra dữ liệu Track đều nằm ở host.

**Status**: accepted

**Considered Options**

- `broker.emqx.io`: tương đương, cũng không cam kết dịch vụ.
- `test.mosquitto.org`: dành riêng cho thử nghiệm, hay gián đoạn.
- Broker riêng hoặc máy chủ của Kumo: phải vận hành và trả phí, ngoài phạm vi spec.
- WebRTC / P2P: vẫn cần máy chủ signaling và STUN/TURN.

**Rủi ro**

- Broker công cộng không có SLA và được công bố là dành cho thử nghiệm: có thể chậm, ngắt, giới hạn tốc độ hoặc đóng bất kỳ lúc nào. Khi đó Jam không dùng được; phần còn lại của Kumo không ảnh hưởng.
- Broker (và ai đọc được log của nó) thấy địa chỉ IP, thời điểm, độ lớn và tần suất tin: biết được những IP nào đang ở chung phòng.
- Broker có thể bỏ, trễ hoặc phát lại tin. Phát lại bị bỏ theo số thứ tự, trừ một khách vừa vào có thể nhận trạng thái cũ của host trước khi nhận trạng thái mới.
- Ai có mã mời đều vào được phòng và đọc được mọi thứ trong đó; không thu hồi được từng khách. Muốn loại ai, host đóng phòng và tạo phòng mới. Khách có thể giả làm khách khác (quyền tính theo phòng, không theo người) hoặc chiếm hết 64 chỗ.
- Không có forward secrecy: ai ghi lại tin và sau này có mã mời sẽ đọc được.
- MQTT đi qua proxy đã đặt trong Settings. Khi Settings để trống (theo Windows), MQTT **không** dùng proxy hệ thống mà nối trực tiếp. Mạng chặn cổng 8883 thì Jam không dùng được.
- `rumqttc` 0.25 kéo theo `rustls-webpki` 0.102, bản cũ so với bản phần còn lại của app dùng; cần theo dõi cảnh báo bảo mật khi phát hành.
