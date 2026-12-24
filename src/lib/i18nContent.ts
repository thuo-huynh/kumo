/** Strings for M4: what Kumo saves out, brings in and reports elsewhere. */
import i18n from "./i18n";

const vi = {
  export: { button: "Xuất", saved: "Đã lưu {{path}}" },
  import: {
    title: "Nhập playlist", open: "Nhập playlist", hint: "File M3U, XSPF, CSV (Exportify, TuneMyMusic, Soundiiz), JSON của Kumo, hoặc link playlist YouTube.",
    file: "Chọn file", link: "Link playlist YouTube", fetch: "Lấy playlist", badLink: "Đây không phải link playlist YouTube.",
    match: "Ghép bài", pause: "Dừng", progress: "Đã ghép {{done}} / {{total}}",
    unsure: "Không chắc ({{count}})", missing: "Không tìm thấy ({{count}})", sure: "Khớp ({{count}})", none: "Không có bài nào trong nhóm này.",
    choice: "Bài thay cho {{title}}", skip: "Bỏ qua", name: "Tên playlist", save_one: "Lưu {{count}} bài", save_other: "Lưu {{count}} bài",
    discard: "Huỷ lần nhập này", saved: "Đã lưu {{name}}",
    spotify: "File zip từ Spotify", spotifyHint: "Từ Spotify: đăng nhập ở dưới, hoặc xin dữ liệu ở trang quyền riêng tư của họ (gói Dữ liệu tài khoản), rồi chọn file zip họ gửi. Cách dùng file không cần đăng nhập.",
    lists: "Nhập những gì", liked: "Bài hát đã thích", albums: "Album", artists: "Nghệ sĩ", listSize: "{{name}} ({{count}})",
    saveAll_one: "Thêm {{count}} mục vào Library", saveAll_other: "Thêm {{count}} mục vào Library",
    savedAll: "Đã thêm {{tracks}} bài, {{playlists}} playlist, {{albums}} album, {{artists}} nghệ sĩ. Phần đã có được giữ nguyên.",
  },
  lyricsOrder: {
    title: "Nguồn lời bài hát", about: "Bản có lời theo từng từ được ưu tiên, sau đó tới thứ tự này. NetEase là dịch vụ ở Trung Quốc; bật lên thì nó thấy tên bài và nghệ sĩ bạn mở lời.",
    lrclib: "LRCLIB, rồi YouTube Music", youtubelrclib: "YouTube Music, rồi LRCLIB", lrclibonly: "Chỉ LRCLIB",
    lrclibnetease: "LRCLIB, YouTube Music, rồi NetEase", neteaselrclib: "NetEase, LRCLIB, rồi YouTube Music",
  },
  recognize: {
    open: "Nhận diện bài đang phát", title: "Bài gì đang phát?",
    about: "Kumo chỉ ghi âm khi bạn bấm nút tròn, tối đa 12 giây. Bản ghi không lưu lại và không gửi đi; chỉ dấu vân tay âm thanh được gửi tới Shazam.",
    microphone: "Nghe bằng micro", computer: "Nghe tiếng của máy", listening: "Đang ghi âm…", stop: "Dừng",
    none: "Không nhận ra bài này. Thử lại ở đoạn có nhạc rõ hơn.", find: "Tìm trong Catalog",
    failed: "Không ghi âm được. Kiểm tra micro và quyền dùng micro trong Windows.",
  },
  lyrics: {
    romanize: "Phiên âm", words: "Theo từng từ", credit: "Lời từ {{name}}, qua YouTube Music",
    elsewhere: "Lời của bản dài {{time}}, không chạy theo nhạc được ở bản này.",
    fitting: "Lời của bản dài {{time}}. Kumo đang canh lại theo bản này…",
    unheard: "Lời của bản dài {{time}}. Để lời tự chạy theo bản này, chọn engine Native hoặc bật giữ lại bài đã nghe trong Cài đặt.",
    fit: "Tự canh lời cho music video", fitAbout: "Kumo tải thêm bản bài hát để so tiếng, chỉ khi bạn đang mở lời.",
  },
  timing: {
    open: "Canh thời gian", words: "Lời, mỗi dòng một câu", start: "Bắt đầu canh", mark: "Đánh dấu dòng này", undo: "Lùi một dòng",
    restart: "Làm lại từ đầu", save: "Lưu", time: "Thời gian của “{{line}}”", saved: "Đã lưu lời.",
    publish: "Gửi lên LRCLIB", confirm: "Gửi lời đã canh của “{{title}}” lên LRCLIB? Ai cũng xem và dùng được, và không rút lại được.",
    send: "Gửi", sending: "Đang gửi…", sent: "Đã gửi lên LRCLIB.",
  },
  video: {
    title: "Video", show: "Hiện video", hide: "Tắt video", looking: "Đang tìm music video…", watch: "Xem music video",
    none: "Không tìm thấy music video cho bài này.", choose: "Chưa chắc đâu là music video. Chọn một bản:", back: "Quay lại bản audio",
    failed: "Không tải được hình. Tiếng vẫn phát bình thường.",
  },
  discord: {
    show: "Hiện bài đang nghe trên Discord", appId: "Application ID",
    hint: "Tạo một ứng dụng ở discord.com/developers/applications rồi dán Application ID vào đây. Tên ứng dụng là tên Discord hiện sau “Đang nghe”.",
  },
  scrobble: {
    about: "Gửi lượt nghe lên ListenBrainz. Private session không gửi gì. Token lấy ở listenbrainz.org/settings.",
    needsWindows: "Cần Windows để giữ token an toàn.", token: "User token", connect: "Kết nối", disconnect: "Ngắt kết nối",
    connected: "Đã kết nối: {{name}}", waiting_one: "{{count}} lượt nghe đang chờ gửi.", waiting_other: "{{count}} lượt nghe đang chờ gửi.",
    refused: "ListenBrainz không nhận token này nữa. Hãy kết nối lại.",
    lastfmAbout: "Gửi lượt nghe lên Last.fm bằng API key của chính bạn. Private session không gửi gì. Bài từ 30 giây trở xuống không được Last.fm tính.",
    makeKey: "Tạo API key trên Last.fm", badKey: "Last.fm không nhận API key hoặc shared secret này.",
    sayYes: "Trang Last.fm vừa mở trong trình duyệt. Bấm cho phép ở đó, rồi quay lại đây.", saidYes: "Tôi đã cho phép", again: "Nhập lại key",
    notYet: "Last.fm chưa nhận được lời cho phép. Hãy bấm cho phép trên trang vừa mở rồi thử lại.",
    lastfmRefused: "Last.fm không nhận kết nối này nữa. Hãy ngắt rồi kết nối lại.",
  },
};

const en: typeof vi = {
  export: { button: "Export", saved: "Saved {{path}}" },
  import: {
    title: "Import a playlist", open: "Import a playlist", hint: "M3U, XSPF, CSV (Exportify, TuneMyMusic, Soundiiz), Kumo's JSON, or a YouTube playlist link.",
    file: "Choose a file", link: "YouTube playlist link", fetch: "Get playlist", badLink: "That is not a YouTube playlist link.",
    match: "Match Tracks", pause: "Stop", progress: "Matched {{done}} of {{total}}",
    unsure: "Not sure ({{count}})", missing: "Not found ({{count}})", sure: "Matched ({{count}})", none: "No Tracks in this group.",
    choice: "Track for {{title}}", skip: "Leave out", name: "Playlist name", save_one: "Save {{count}} Track", save_other: "Save {{count}} Tracks",
    discard: "Discard this import", saved: "Saved {{name}}",
    spotify: "Zip file from Spotify", spotifyHint: "From Spotify: sign in below, or ask for your data on their privacy page (the Account data package), then choose the zip they send. The file needs no sign-in.",
    lists: "What to import", liked: "Liked songs", albums: "Albums", artists: "Artists", listSize: "{{name}} ({{count}})",
    saveAll_one: "Add {{count}} item to the Library", saveAll_other: "Add {{count}} items to the Library",
    savedAll: "Added {{tracks}} Tracks, {{playlists}} playlists, {{albums}} albums and {{artists}} Artists. What was there stays as it was.",
  },
  lyricsOrder: {
    title: "Lyrics sources", about: "Lyrics timed word by word come first, then this order. NetEase is a service in China; when on, it sees the title and Artist of songs whose lyrics you open.",
    lrclib: "LRCLIB, then YouTube Music", youtubelrclib: "YouTube Music, then LRCLIB", lrclibonly: "LRCLIB only",
    lrclibnetease: "LRCLIB, YouTube Music, then NetEase", neteaselrclib: "NetEase, LRCLIB, then YouTube Music",
  },
  recognize: {
    open: "Recognize what is playing", title: "What song is this?",
    about: "Kumo records only when you press the round button, for up to 12 seconds. The recording is not kept or sent; only its audio fingerprint goes to Shazam.",
    microphone: "Listen with the microphone", computer: "Listen to this computer", listening: "Recording…", stop: "Stop",
    none: "Not recognized. Try again at a clearer part of the song.", find: "Find in the Catalog",
    failed: "Could not record. Check the microphone and its permission in Windows.",
  },
  lyrics: {
    romanize: "Romanize", words: "Word by word", credit: "Lyrics from {{name}}, by way of YouTube Music",
    elsewhere: "Words of the {{time}} recording. They cannot follow the music of this one.",
    fitting: "Words of the {{time}} recording. Kumo is timing them to this one…",
    unheard: "Words of the {{time}} recording. For them to follow this one, choose the Native engine or keep played songs in Settings.",
    fit: "Time lyrics to music videos", fitAbout: "Kumo also fetches the song itself to compare the sound, only while its lyrics are open.",
  },
  timing: {
    open: "Time the lines", words: "Lyrics, one line each", start: "Start timing", mark: "Mark this line", undo: "Back one line",
    restart: "Start over", save: "Save", time: "Time of “{{line}}”", saved: "Lyrics saved.",
    publish: "Publish to LRCLIB", confirm: "Publish your synced lyrics of “{{title}}” to LRCLIB? Anyone can see and use them, and they cannot be taken back.",
    send: "Publish", sending: "Publishing…", sent: "Published to LRCLIB.",
  },
  video: {
    title: "Video", show: "Show video", hide: "Hide video", looking: "Looking for the music video…", watch: "Watch the music video",
    none: "No music video was found for this song.", choose: "Not sure which is the music video. Choose one:", back: "Back to the audio version",
    failed: "The picture could not be loaded. The sound goes on.",
  },
  discord: {
    show: "Show what I listen to on Discord", appId: "Application ID",
    hint: "Create an application at discord.com/developers/applications and paste its Application ID here. Discord shows its name after “Listening to”.",
  },
  scrobble: {
    about: "Sends what you listen to ListenBrainz. A Private session sends nothing. The token is at listenbrainz.org/settings.",
    needsWindows: "Keeping the token safe needs Windows.", token: "User token", connect: "Connect", disconnect: "Disconnect",
    connected: "Connected as {{name}}", waiting_one: "{{count}} listen waiting to be sent.", waiting_other: "{{count}} listens waiting to be sent.",
    refused: "ListenBrainz no longer takes this token. Connect again.",
    lastfmAbout: "Sends what you listen to Last.fm with an API key of your own. A Private session sends nothing. Last.fm does not count songs of 30 seconds or less.",
    makeKey: "Create an API key at Last.fm", badKey: "Last.fm refused this API key or shared secret.",
    sayYes: "A page of Last.fm opened in your browser. Allow access there, then come back here.", saidYes: "I allowed it", again: "Enter the key again",
    notYet: "Last.fm has not been told yes yet. Allow access on the page that opened, then try again.",
    lastfmRefused: "Last.fm no longer takes this connection. Disconnect, then connect again.",
  },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
