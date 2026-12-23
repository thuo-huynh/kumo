/** Strings for what is kept on this computer. */
import i18n from "./i18n";

const vi = {
  tab: { downloads: "Đã tải" },
  downloads: {
    title: "Tải về và nghe khi mất mạng", get: "Tải về", remove: "Xoá bản tải", keep: "Giữ offline", kept: "Đang giữ offline",
    keepHint: "Bài thêm vào danh sách này sẽ tự tải, bài bỏ ra sẽ tự xoá.", progress: "{{done}} / {{total}} bài",
    done: "Đã tải", waiting: "Đang chờ tải", failed: "Tải không được", getting: "Đang tải, {{percent}}%", retry: "Thử lại bài lỗi",
    pause: "Tạm dừng tải", resume: "Tiếp tục tải", active: "Chưa tải xong", empty: "Chưa có gì được tải. Chọn “Tải về” ở menu của một bài, hoặc “Giữ offline” ở album và playlist.",
    byList: "“{{title}}” vẫn được giữ vì nằm trong một danh sách đang giữ offline.",
    used: "Bản tải: {{downloads}}. Song cache: {{cache}}.", folder: "Thư mục tải", choose: "Chọn thư mục", reset: "Dùng thư mục mặc định",
    folderHint: "Áp dụng cho bài tải từ giờ; bài đã tải nằm yên chỗ cũ.", clear: "Xoá hết bản tải", sure: "Xoá {{size}} bản tải và thôi giữ mọi danh sách?", yes: "Xoá", no: "Không",
    offline: "Không có mạng. Chỉ các bài đã tải phát được.", needsNetwork: "Cần mạng", cache: "Song cache", cacheOff: "Tắt",
    cacheHint: "Giữ lại các bài vừa nghe để lần sau không phải tải lại. Đầy thì bỏ bài lâu chưa nghe nhất; bản tải của bạn không bị đụng tới. Bản 256 kbps của Premium không được lưu.",
    clearCache: "Xoá song cache",
  },
};

const en: typeof vi = {
  tab: { downloads: "Downloads" },
  downloads: {
    title: "Downloads and offline", get: "Download", remove: "Delete download", keep: "Keep offline", kept: "Kept offline",
    keepHint: "Tracks added to this list are downloaded, ones taken out are deleted.", progress: "{{done}} of {{total}} Tracks",
    done: "Downloaded", waiting: "Waiting to download", failed: "Could not download", getting: "Downloading, {{percent}}%", retry: "Retry failed",
    pause: "Pause downloads", resume: "Resume downloads", active: "Not finished", empty: "Nothing is downloaded yet. Pick “Download” in a Track's menu, or “Keep offline” on an album or playlist.",
    byList: "“{{title}}” stays, because a list that is kept offline has it.",
    used: "Downloads: {{downloads}}. Song cache: {{cache}}.", folder: "Download folder", choose: "Choose a folder", reset: "Use the default folder",
    folderHint: "For downloads from now on; earlier ones stay where they are.", clear: "Delete all downloads", sure: "Delete {{size}} of downloads and stop keeping every list?", yes: "Delete", no: "No",
    offline: "No network. Only downloaded Tracks can play.", needsNetwork: "Needs a network", cache: "Song cache", cacheOff: "Off",
    cacheHint: "Keeps the songs you just played so they are not fetched again. When full, the one not played for longest goes; your downloads are never touched. Premium's 256 kbps audio is not kept.",
    clearCache: "Empty the song cache",
  },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
