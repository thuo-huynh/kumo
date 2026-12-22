# DLNA và Sonos: UPnP viết tay, hỏi trạng thái mỗi giây, stream AAC

DLNA renderer và Sonos cùng dùng UPnP AVTransport / RenderingControl qua SOAP, nên dùng một `Renderer` (`cast/upnp.rs`) sau cùng interface với Chromecast (ADR-0017).

- **Tìm**: SSDP M-SEARCH tự viết. Địa chỉ mô tả thiết bị và địa chỉ điều khiển phải là IP nội bộ của chính máy đã trả lời; HTTP tới thiết bị không qua proxy người dùng, không theo redirect.
- **Sonos**: hỏi `ZoneGroupTopology` và chỉ liệt kê coordinator của mỗi nhóm ("Bếp + 1"). Âm lượng chỉ chỉnh loa coordinator, chưa chỉnh cả nhóm.
- **Trạng thái**: hỏi `GetTransportInfo` / `GetPositionInfo` mỗi giây thay vì đăng ký GENA (khỏi phải mở thêm server nhận sự kiện). `STOPPED` cách cuối bài dưới 5 giây là hết bài; sớm hơn, hoặc `TrackURI` không còn là của Kumo, là thiết bị bị người khác lấy: giữ vị trí như khi mất kết nối.
- **AAC**: nhiều loa không giải mã được WebM/Opus, nên DLNA và Sonos luôn nhận M4A/AAC của cùng video (`resolve_aac`, lọc container mp4; yt-dlp `bestaudio[ext=m4a]`). Chromecast nhận đúng stream Player đang dùng.
- Không có thư viện UPnP: các crate hiện có kéo thêm nhiều phụ thuộc cho vài lời gọi SOAP; chỉ dùng `roxmltree` để đọc XML.

**Status**: accepted (chờ kiểm trên thiết bị thật)
