/** Strings for podcasts, audiobooks and internet radio. */
import i18n from "./i18n";

const vi = {
  shows: {
    podcasts: "Podcast", books: "Audiobook",
    search: "Tìm podcast, hoặc dán link RSS", find: "Tìm", openFeed: "Mở feed",
    searchBooks: "Tìm audiobook theo tên", booksAbout: "Sách nói thuộc phạm vi công cộng, do tình nguyện viên LibriVox đọc.",
    genre: "Thể loại", language: "Ngôn ngữ", any: "Tất cả", next: "Trang sau", previous: "Trang trước",
    results: "Kết quả", nothing: "Không tìm thấy gì.",
    unfinished: "Nghe tiếp", latest: "Tập mới", yourPodcasts: "Đang theo dõi", yourBooks: "Tủ sách",
    emptyPodcasts: "Chưa theo dõi podcast nào. Chọn một podcast phổ biến ở dưới, hoặc tìm theo tên.", emptyBooks: "Chưa có sách nào trong tủ. Chọn một cuốn ở dưới, hoặc tìm theo tên.",
    subscribe: "Theo dõi", subscribed: "Đang theo dõi", keepBook: "Thêm vào tủ sách", keptBook: "Trong tủ sách",
    refresh: "Tìm tập mới", resume: "Nghe tiếp", start: "Nghe từ đầu", playLatest: "Nghe tập mới nhất",
    left: "còn {{time}}", played: "Đã nghe", markPlayed: "Đánh dấu đã nghe", markUnplayed: "Đánh dấu chưa nghe",
    parts_one: "{{count}} phần", parts_other: "{{count}} phần",
    content: "Nội dung", notes: "Ghi chú", chapters: "Chapter", transcript: "Lời thoại", noNotes: "Không có ghi chú.",
    finding: "Podcast này không kèm lời thoại. Đang tìm phụ đề của tập này trên YouTube…",
    noTranscript: "Podcast này không kèm lời thoại, và trên YouTube cũng không có phụ đề của tập này.",
    transcriptFailed: "Podcast này không kèm lời thoại, và lúc này không lấy được phụ đề từ YouTube.",
    fromYouTube: "Phụ đề từ YouTube",
    back: "Lùi 15 giây", forward: "Tới 30 giây", speed: "Tốc độ",
    trimSilence: "Cắt khoảng lặng", voiceBoost: "Làm rõ giọng nói", nativeOnly: "Cần engine native, chọn trong Settings.",
    people: "Người nói: {{names}}",
  },
  stations: {
    title: "Đài radio", search: "Tìm đài theo tên", country: "Quốc gia", tag: "Thể loại, ví dụ jazz",
    favourites: "Đài yêu thích", popularIn: "Phổ biến ở {{country}}", votes: "Được bình chọn nhiều", clicks: "Đang nghe nhiều", overview: "Về trang đầu", genres: "Thể loại", emptyFavourites: "Chưa có đài yêu thích. Bấm trái tim cạnh một đài để giữ đài đó ở đây.",
    add: "Thêm {{name}} vào đài yêu thích", remove: "Bỏ {{name}} khỏi đài yêu thích",
    live: "Trực tiếp", dead: "Đài này hiện không phát. Hãy thử lại sau hoặc chọn đài khác.",
    about: "Danh bạ do cộng đồng radio-browser.info giữ.", onAir: "Đang phát: {{title}}",
  },
};

const en: typeof vi = {
  shows: {
    podcasts: "Podcasts", books: "Audiobooks",
    search: "Search podcasts, or paste an RSS link", find: "Search", openFeed: "Open feed",
    searchBooks: "Search audiobooks by title", booksAbout: "Books in the public domain, read by the volunteers of LibriVox.",
    genre: "Genre", language: "Language", any: "All", next: "Next page", previous: "Previous page",
    results: "Results", nothing: "Nothing found.",
    unfinished: "Continue listening", latest: "New episodes", yourPodcasts: "Subscriptions", yourBooks: "Your books",
    emptyPodcasts: "No subscriptions yet. Pick one of the popular podcasts below, or search by name.", emptyBooks: "No books on your shelf yet. Pick one below, or search by title.",
    subscribe: "Subscribe", subscribed: "Subscribed", keepBook: "Add to your books", keptBook: "In your books",
    refresh: "Check for new episodes", resume: "Continue", start: "Start from the beginning", playLatest: "Play the latest",
    left: "{{time}} left", played: "Played", markPlayed: "Mark as played", markUnplayed: "Mark as not played",
    parts_one: "{{count}} part", parts_other: "{{count}} parts",
    content: "Content", notes: "Notes", chapters: "Chapters", transcript: "Transcript", noNotes: "There are no notes.",
    finding: "This podcast comes without a transcript. Looking for captions of this episode on YouTube…",
    noTranscript: "This podcast comes without a transcript, and YouTube has no captions of this episode.",
    transcriptFailed: "This podcast comes without a transcript, and its captions could not be fetched from YouTube just now.",
    fromYouTube: "Captions from YouTube",
    back: "Back 15 seconds", forward: "Forward 30 seconds", speed: "Speed",
    trimSilence: "Trim silence", voiceBoost: "Voice boost", nativeOnly: "Needs the native engine, chosen in Settings.",
    people: "With {{names}}",
  },
  stations: {
    title: "Radio stations", search: "Search stations by name", country: "Country", tag: "Genre, such as jazz",
    favourites: "Favourite stations", popularIn: "Popular in {{country}}", votes: "Most voted for", clicks: "Playing most now", overview: "Back to the overview", genres: "Genres", emptyFavourites: "No favourite stations yet. Press the heart beside one to keep it here.",
    add: "Add {{name}} to favourite stations", remove: "Remove {{name}} from favourite stations",
    live: "Live", dead: "This station is not on the air now. Try again later, or choose another.",
    about: "A directory kept by the community of radio-browser.info.", onAir: "On air: {{title}}",
  },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
