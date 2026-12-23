/** Strings for casting. */
import i18n from "./i18n";

const vi = {
  cast: {
    title: "Phát ra loa hoặc TV",
    about: "Thiết bị trong cùng mạng. Trong lúc phát, Kumo chuyển tiếp âm thanh qua mạng nội bộ, không mã hoá.",
    searching: "Đang tìm thiết bị…",
    none: "Không thấy thiết bị nào. Kiểm tra thiết bị cùng Wi-Fi và tường lửa cho phép Kumo.",
    refresh: "Tìm lại", find: "Loa và TV trong nhà", open: "Tìm thiết bị",
    connecting: "Đang kết nối…",
    stop: "Ngừng phát ra thiết bị",
    playingOn: "Đang phát trên {{name}}",
    lost: "Mất kết nối với {{name}}. Vị trí đang nghe vẫn được giữ.",
    playHere: "Phát trên máy này",
    dismiss: "Đóng",
    noSpeed: "Thiết bị này phát ở tốc độ thường",
    kind: { chromecast: "Chromecast", dlna: "DLNA", sonos: "Sonos" },
  },
};

const en: typeof vi = {
  cast: {
    title: "Play on a speaker or TV",
    about: "Devices on the same network. While casting, Kumo relays the audio over the local network, unencrypted.",
    searching: "Looking for devices…",
    none: "No devices found. Check that they are on the same Wi-Fi and that the firewall lets Kumo through.",
    refresh: "Search again", find: "Speakers and TVs at home", open: "Find devices",
    connecting: "Connecting…",
    stop: "Stop casting",
    playingOn: "Playing on {{name}}",
    lost: "Lost the connection to {{name}}. Your place is kept.",
    playHere: "Play on this computer",
    dismiss: "Dismiss",
    noSpeed: "This device plays at normal speed",
    kind: { chromecast: "Chromecast", dlna: "DLNA", sonos: "Sonos" },
  },
};

i18n.addResourceBundle("vi", "translation", vi, true, true);
i18n.addResourceBundle("en", "translation", en, true, true);
