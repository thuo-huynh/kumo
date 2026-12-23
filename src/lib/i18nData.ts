/** Strings for history, Queues, statistics, rules and Smart lists. */
import i18n from "./i18n";

const vi = {
  smartLists: {
    title: "Dành cho bạn", daylist: "Daylist", morning: "Daylist buổi sáng", afternoon: "Daylist buổi chiều",
    evening: "Daylist buổi tối", night: "Daylist đêm khuya", dailyMix: "Daily mix", monthFavourites: "Yêu thích tháng này",
    discovery: "Khám phá", forgotten: "Like bị quên", bestAll: "Hay nhất mọi thời", bestYear: "Hay nhất {{year}}",
    empty: "Hãy nghe thêm một thời gian để Kumo làm danh sách cho bạn.", gone: "Danh sách này chưa đủ dữ liệu.",
    nothingNew: "Chưa tìm được bài mới.", save: "Lưu thành Library playlist", saved: "Đã lưu {{name}}", back: "Dành cho bạn",
  },
  rules: {
    new: "Playlist theo luật mới", edit: "Sửa luật", hint: "Tự cập nhật từ Library và lịch sử nghe.", empty: "Chưa có playlist theo luật.",
    none: "Chưa có Track nào khớp.", save: "Lưu", add: "Thêm điều kiện", remove: "Bỏ điều kiện", invalid: "Hãy đặt tên, và điền tên Artist nếu dùng.",
    condition: "Điều kiện", liked: "Đã Like", plays: "Số lần nghe", artist: "Artist", is: "Có", isNot: "Không",
    comparison: "So sánh", atLeast: "Ít nhất", atMost: "Nhiều nhất", days: "Trong số ngày gần đây (trống: mọi lúc)",
    contains: "Tên chứa", bpm: "BPM", min: "BPM từ", max: "BPM đến", excludes: "Tên không chứa", artistName: "Tên Artist", deleteTitle: "Xoá “{{name}}”?",
  },
  stats: {
    title: "Thống kê", week: "7 ngày", month: "30 ngày", all: "Tất cả",
    plays: "Lượt nghe", time: "Thời gian nghe", hours: "{{h}} giờ {{m}} phút", minutes: "{{m}} phút",
    times_one: "{{count}} lượt", times_other: "{{count}} lượt",
    tracks: "Track hàng đầu", artists: "Artist hàng đầu", albums: "Album hàng đầu",
    year: "Year in review", yearLabel: "Năm", save: "Lưu ảnh", saved: "Đã lưu ảnh vào {{path}}", back: "Thống kê",
    heatmap: "Giờ nghe", less: "Ít", more: "Nhiều",
    empty: "Chưa có gì để thống kê. Một lượt nghe được tính khi nghe quá nửa bài hoặc 4 phút.",
  },
  tab: { rules: "Theo luật" },
  queues: { name: "Queue {{n}}", new: "Queue mới", delete: "Đóng Queue này" },
  history: {
    title: "Lịch sử nghe",
    private: "Private session",
    privateHint: "Không ghi lịch sử, thống kê hay gu nghe cho tới khi tắt hoặc đóng Kumo.",
    privateOn: "Private session đang bật. Bấm để tắt.",
    privateBadge: "Private session",
    deleteAll: "Xoá toàn bộ lịch sử",
    deleteRange: "Xoá các ngày này",
    from: "Từ ngày",
    to: "Đến ngày",
    confirmAll: "Xoá toàn bộ lịch sử nghe?",
    confirmRange: "Xoá lịch sử từ {{from}} đến {{to}}?",
    deleted: "Đã xoá lịch sử.",
    import: "Nhập lịch sử nghe", importing: "Đang đọc…",
    importHint: "File zip, JSON hoặc CSV đã xuất từ Spotify, Last.fm hay ListenBrainz. Lượt nghe giữ đúng thời điểm và không được gửi đi scrobble.",
    imported: "Đã thêm {{added}} lượt nghe, bỏ qua {{known}} lượt đã có.", importSkipped: "Không phải lịch sử nghe: {{files}}",
  },
};

const en: typeof vi = {
  smartLists: {
    title: "Made for you", daylist: "Daylist", morning: "Morning daylist", afternoon: "Afternoon daylist",
    evening: "Evening daylist", night: "Late night daylist", dailyMix: "Daily mix", monthFavourites: "This month's favourites",
    discovery: "Discovery", forgotten: "Forgotten likes", bestAll: "Best of all time", bestYear: "Best of {{year}}",
    empty: "Listen a while and Kumo will make lists for you.", gone: "There is not enough for this list yet.",
    nothingNew: "Nothing new found yet.", save: "Save as Library playlist", saved: "Saved {{name}}", back: "Made for you",
  },
  rules: {
    new: "New rule playlist", edit: "Edit rules", hint: "Kept up to date from the Library and the listening history.", empty: "No rule playlists yet.",
    none: "No Track matches yet.", save: "Save", add: "Add condition", remove: "Remove condition", invalid: "Give it a name, and an Artist name where one is asked.",
    condition: "Condition", liked: "Liked", plays: "Plays", artist: "Artist", is: "Is", isNot: "Is not",
    comparison: "Comparison", atLeast: "At least", atMost: "At most", days: "In the last days (empty: ever)",
    bpm: "BPM", min: "BPM from", max: "BPM to", contains: "Name contains", excludes: "Name does not contain", artistName: "Artist name", deleteTitle: "Delete “{{name}}”?",
  },
  stats: {
    title: "Statistics", week: "7 days", month: "30 days", all: "All time",
    plays: "Plays", time: "Time listened", hours: "{{h}} h {{m}} min", minutes: "{{m}} min",
    times_one: "{{count}} play", times_other: "{{count}} plays",
    tracks: "Top tracks", artists: "Top artists", albums: "Top albums",
    year: "Year in review", yearLabel: "Year", save: "Save image", saved: "Image saved to {{path}}", back: "Statistics",
    heatmap: "Listening hours", less: "Less", more: "More",
    empty: "Nothing to count yet. A listen counts past half of a Track or four minutes.",
  },
  tab: { rules: "Rules" },
  queues: { name: "Queue {{n}}", new: "New Queue", delete: "Close this Queue" },
  history: {
    title: "Listening history",
    private: "Private session",
    privateHint: "No history, statistics or taste are recorded until you turn it off or close Kumo.",
    privateOn: "Private session is on. Press to turn it off.",
    privateBadge: "Private session",
    deleteAll: "Delete all history",
    deleteRange: "Delete these days",
    from: "From",
    to: "To",
    confirmAll: "Delete all of the listening history?",
    confirmRange: "Delete the history from {{from}} to {{to}}?",
    deleted: "History deleted.",
    import: "Import listening history", importing: "Reading…",
    importHint: "A zip, JSON or CSV file exported from Spotify, Last.fm or ListenBrainz. Listens keep their own times and are not scrobbled.",
    imported: "Added {{added}} listens; {{known}} were here already.", importSkipped: "Not a listening history: {{files}}",
  },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
