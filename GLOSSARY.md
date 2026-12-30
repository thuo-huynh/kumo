# Kumo

Từ vựng domain của Kumo — trình phát nhạc desktop đọc catalog YouTube Music và lưu thư viện của người dùng trên máy.
Chỉ chứa ngôn ngữ domain, không chứa chi tiết kỹ thuật.

## Language

### Catalog

**Catalog**:
Nguồn dữ liệu công khai của YouTube Music mà Kumo đọc (trang chủ, tìm kiếm, album, nghệ sĩ, playlist). Không gồm dữ liệu người dùng.
_Avoid_: Thư viện, library, nguồn

**Track**:
Một thứ nghe được trong Catalog hoặc trong Library, có tiêu đề, Artist, Album, thời lượng và ảnh bìa. Track của Catalog gắn với một video YouTube; Track từ nguồn khác (file trên máy, tập podcast, chương sách, đài radio internet) thì không.
_Avoid_: Song, bài, item, media

**Artist**:
Nghệ sĩ biểu diễn trong Catalog, có trang riêng với các bài hát hàng đầu, album và đĩa đơn.
_Avoid_: Ca sĩ, performer, creator

**Album**:
Tập hợp các Track được phát hành cùng nhau bởi một Artist.
_Avoid_: Đĩa, release

**Catalog playlist**:
Playlist có sẵn trên YouTube Music; chỉ đọc, người dùng không sửa được trong Kumo.
_Avoid_: Playlist (khi nói về playlist của YouTube Music), YT playlist

**Nguồn Trang chủ** (Home source):
Nơi các mục gợi ý của Trang chủ được lấy: YouTube Music hoặc Spotify. Không đổi Catalog, tìm kiếm hay nguồn phát.
_Avoid_: Nguồn nhạc, provider, chế độ Spotify

**Quốc gia nghe nhạc** (Listening country):
Nơi người dùng sống, theo Windows hoặc do họ chọn; quyết định bảng xếp hạng nhạc, podcast và Station được gợi ý. Không phải quốc gia của tài khoản Spotify.
_Avoid_: Vùng, region, market

**Mục theo vùng** (Regional shelf):
Mục mà Spotify hiện cho mọi người ở quốc gia của tài khoản, khác với mục làm riêng cho người dùng.
_Avoid_: Mục Brazil, mục chung

### Library

**Library** (Thư viện):
Toàn bộ dữ liệu người dùng lưu trên máy: Liked Songs, Library playlist, Saved album và Followed artist.
_Avoid_: Bộ sưu tập, collection, tài khoản

**Library playlist**:
Playlist do người dùng tạo và sở hữu trong Kumo; sửa được (thêm, xoá, đổi tên, sắp xếp lại Track).
_Avoid_: Playlist (khi nói về playlist người dùng), custom playlist

**Liked Songs**:
Library playlist đặc biệt, luôn tồn tại, chứa mọi Track người dùng đã thích; không xoá được.
_Avoid_: Favorites, yêu thích, heart list

**Like** (Thích):
Hành động thêm một Track vào Liked Songs; bỏ Like thì xoá Track khỏi đó.

**Smart list** (Dành cho bạn):
Danh sách Track Kumo tự làm trên máy từ Listening history và Like (daylist, daily mix, favourites tháng, khám phá, forgotten likes, best of); bỏ qua thứ bị chặn hoặc Snooze, và lưu được thành Library playlist.
_Avoid_: Playlist thông minh, smart playlist, Rule-based playlist

**Snooze**:
Chặn tạm một Track hay Artist khỏi việc tự phát và Smart list trong 30 ngày.
_Avoid_: Ẩn, mute

**Rule-based playlist** (Playlist theo luật):
Danh sách Track khớp mọi điều kiện người dùng đặt (đã Like, số lần nghe, Artist), tự cập nhật; không thêm bớt tay được.
_Avoid_: Smart playlist, dynamic playlist, Smart list (đó là danh sách Kumo tự làm)

**Saved album**:
Album của Catalog được người dùng lưu vào Library.
_Avoid_: Album đã lưu, followed album

**Followed artist**:
Artist của Catalog được người dùng theo dõi trong Library.
_Avoid_: Artist đã lưu, subscribed artist

**Download** (Bản tải):
Âm thanh gốc của một Track mà người dùng chủ động tải về máy; chỉ mất khi người dùng xoá hoặc khi không còn danh sách nào giữ nó.
_Avoid_: Song cache, offline copy

**Keep offline** (Giữ offline):
Giữ một playlist hay Album trên máy: Track vào danh sách thì được tải, ra khỏi danh sách thì Download bị xoá nếu không gì khác giữ.
_Avoid_: Sync, pin

**Song cache**:
Chỗ Kumo tự giữ lại bài vừa phát trong một giới hạn dung lượng; đầy thì bỏ bài lâu chưa nghe nhất. Không bao giờ đụng tới Download.
_Avoid_: Download, bộ nhớ tạm

**Local file** (File trên máy):
Một file nhạc của người dùng, đọc tại chỗ từ một Local folder. Khác Download ở chỗ Kumo không tạo ra và không bao giờ xoá nó.
_Avoid_: Download, import

**Local folder**:
Thư mục người dùng chỉ cho Kumo để tìm Local file; Kumo theo dõi nó khi đang chạy.
_Avoid_: Library folder, watch folder

### Phát nhạc

**Player**:
Thành phần sở hữu Queue và trạng thái phát (đang phát, tạm dừng, đang tải).
_Avoid_: Engine, audio engine (đó là thành phần phát âm thanh)

**Queue** (Hàng đợi):
Danh sách Track sẽ được phát, luôn có đúng một Track hiện tại trừ khi rỗng; người dùng thay đổi được thứ tự, thêm hoặc bỏ Track. Người dùng giữ được tối đa 10 Queue, mỗi Queue có vị trí, Shuffle và Repeat riêng, còn nguyên sau khi mở lại Kumo.
_Avoid_: Playlist phát, danh sách phát

**Active queue**:
Queue duy nhất đang được Player phát và điều khiển; media keys, Mini player và mọi điều khiển đều tác động lên nó.
_Avoid_: Queue hiện tại (dễ nhầm với Track hiện tại)

**Play next**:
Chèn Track vào ngay sau Track hiện tại trong Queue.
_Avoid_: Phát tiếp, queue next

**Add to queue**:
Thêm Track vào cuối Queue.
_Avoid_: Thêm vào hàng đợi, enqueue

**Shuffle**:
Trạng thái phát trong đó thứ tự phát của Queue được ngẫu nhiên hoá mà không làm mất thứ tự gốc.
_Avoid_: Trộn bài, random

**Repeat**:
Chế độ lặp của Queue: off (hết Queue thì dừng), all (lặp lại cả Queue) hoặc one (lặp lại Track hiện tại).
_Avoid_: Loop, lặp lại

**AutoMix**:
Cách chuyển bài của engine native khớp beat, bar và phrase của hai Track rồi đổi bassline giữa chừng; khi nhịp của một bên không chắc thì là crossfade thường.
_Avoid_: Mix (là loại Playlist do YouTube Music tạo), DJ mode

**Smart reorder** (Sắp xếp thông minh):
Sắp lại các Track theo tempo và key để chuyển bài mượt hơn; xem trước rồi mới áp dụng và hoàn tác được.
_Avoid_: Shuffle (là thứ tự ngẫu nhiên)

**Listening history** (Lịch sử nghe):
Các lượt nghe Kumo ghi trên máy: Track nào, lúc nào, nghe bao lâu, nghe hết hay bỏ qua. Một lượt được tính khi nghe quá nửa bài hoặc 4 phút.
_Avoid_: Recently played, log, analytics

**Private session**:
Khoảng thời gian người dùng bật để Kumo không ghi gì vào Listening history; hết khi tắt hoặc đóng Kumo.
_Avoid_: Chế độ ẩn danh, incognito

**Now Playing**:
Trạng thái và màn hình của Track đang phát: tiêu đề, Artist, ảnh bìa, tiến độ và điều khiển phát.
_Avoid_: Đang phát, player (khi nói về màn hình hoặc trạng thái)

**Lyrics**:
Lời của một Track, lấy từ nguồn lời bên ngoài hoặc từ file `.lrc` người dùng nạp.
_Avoid_: Lời bài hát (khi đặt tên trong code), subtitle

**Synced lyrics**:
Lyrics có mốc thời gian theo từng dòng, nên biết được dòng đang hát.
_Avoid_: Karaoke (đó là cách hiển thị Synced lyrics toàn màn hình)

**Radio**:
Danh sách Track tương tự một hạt giống (Track, Artist, Album, thể loại hay mood), lấy từ Catalog, bỏ thứ bị chặn và xếp theo gu nghe trên máy.
_Avoid_: Mix, đài (đó là Station)

**Autoplay**:
Thêm Radio của Track cuối vào Queue khi sắp hết, lúc Repeat tắt; tắt được trong Settings.
_Avoid_: Endless queue, radio tự động

**Smart shuffle** (Enhance):
Chèn Track gợi ý, có đánh dấu, vào giữa các Track sắp phát; bỏ đi thì còn lại đúng danh sách của người dùng.
_Avoid_: Shuffle (đó là đảo thứ tự)

**Blend**:
Playlist chung và điểm hợp gu của hai người, tạo trong một Jam khi cả hai đồng ý, hoặc từ file gu nhạc họ gửi cho nhau.
_Avoid_: Mix chung

### Giao diện

**Accent**:
Màu nhấn của giao diện, lấy từ Theme, từ ảnh bìa của Track đang phát, hoặc do người dùng tự chọn.
_Avoid_: Màu chính, primary color, highlight

**Mini player**:
Chế độ thu nhỏ của cửa sổ Kumo, luôn nằm trên, có ba cỡ: dải, vuông, rộng.
_Avoid_: Widget, popup player

**Command palette**:
Ô gõ lệnh mở bằng bàn phím để tìm Track, trang và lệnh.
_Avoid_: Quick search, launcher

**Theme**:
Một bộ màu có tên cho cả giao diện, thuộc loại tối hoặc sáng, có sẵn hoặc do người dùng tạo. Khi theo Windows, Kumo chuyển giữa một Theme tối và một Theme sáng người dùng đã chọn.
_Avoid_: Chế độ tối, skin, palette

**Glow** (Ánh màu nền):
Hai màu ánh của Theme pha vào nền thành những mảng mờ, trôi chậm quanh cửa sổ khi đang phát; người dùng chỉnh được độ đậm, chọn kiểu chuyển động (Mây mềm, Giọt lava, Đứng yên), thời gian đi một vòng, hoặc tắt.
_Avoid_: Edge light (viền sáng quanh cửa sổ khi đang phát), blur

### Đài, podcast và sách nói

**Station** (Đài):
Đài radio phát trực tiếp trên internet. Không có điểm cuối, không tua, không tải, không tính lượt nghe; bấm phát lại là nghe từ hiện tại.
_Avoid_: Radio (đó là danh sách Track Kumo tự ghép), channel, stream

**Show**:
Một podcast hoặc một audiobook: thứ có trang riêng và gồm nhiều phần. Theo dõi podcast (subscribe) hay thêm sách vào tủ đều là giữ Show đó.
_Avoid_: Series, channel, program

**Episode** (Tập) / **Part** (Phần):
Một tập podcast / tên chung cho tập podcast và chương sách. Mỗi phần phát như một Track, có vị trí nghe dở riêng, và không vào lịch sử nghe hay stats.
_Avoid_: Bài, item

**Chapter**:
Đoạn có tên bên trong một tập podcast, bấm để nhảy tới. Chương của audiobook là Phần, không phải Chapter.
_Avoid_: Section, marker

**Trim silence**:
Cắt ngắn khoảng lặng dài khi phát lời nói; thời gian trên thanh tiến trình vẫn là thời gian của bản gốc.
_Avoid_: Skip silence, smart speed

**Voice boost**:
Làm giọng nói rõ và đều hơn. Chỉ áp dụng cho podcast và audiobook.
_Avoid_: Normalize (cái đó chỉnh độ lớn cả Track)

### Thiết bị khác

**Phone remote**:
Trang mở trên điện thoại cùng mạng nội bộ để xem và điều khiển Player, hoặc nghe ngay trên điện thoại.
_Avoid_: Web remote, companion app

**Paired device** (Thiết bị đã ghép):
Trình duyệt đã quét mã ghép của Kumo và còn quyền dùng Phone remote cho đến khi bị thu hồi.
_Avoid_: Client, session

**Cast device**:
Loa hoặc TV trong cùng mạng nội bộ (Chromecast, Android TV, DLNA, Sonos) mà Kumo đang hoặc có thể phát ra; Queue vẫn do Player của Kumo giữ.
_Avoid_: Receiver, renderer, output device (đó là thiết bị âm thanh của máy)

**Jam**:
Phòng nghe chung: host phát và quyết định, khách nghe theo và đề nghị thêm Track.
_Avoid_: Party, listen along, group session

**Host** / **Guest** (khách):
Người tạo Jam, sở hữu Queue của phòng / người vào Jam bằng lời mời.

### Trang web

**Idea** (Góp ý):
Một điều người dùng muốn Kumo làm hoặc sửa, viết trên trang web và hiện công khai.
_Avoid_: Issue (đó là việc trên GitHub), ticket, post

**Vote** (Phiếu):
Một trình duyệt ủng hộ một Idea; mỗi trình duyệt có một phiếu cho mỗi Idea và rút lại được.
_Avoid_: Like (đó là của Track)
