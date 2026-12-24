"""Cuts the fonts of the installer out of assets/fonts: fixed weights, because GDI cannot set a
variable font, under names of their own, with only the letters of Vietnamese and English.
Needs fonttools. Run from the repository root; the result is committed."""
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

OUT = "src-tauri/installer/fonts/"
VIETNAMESE = "ăâđêôơưĂÂĐÊÔƠƯàảãáạằẳẵắặầẩẫấậèẻẽéẹềểễếệìỉĩíịòỏõóọồổỗốộờởỡớợùủũúụừửữứựỳỷỹýỵ"
LETTERS = {ord(c) for c in VIETNAMESE + VIETNAMESE.upper() + "…–—“”‘’·×"} | set(range(0x20, 0x7F)) | set(range(0xA0, 0x100))


def cut(source, axes, name, letters):
    font = instantiateVariableFont(TTFont(f"assets/fonts/{source}"), axes)
    options = subset.Options(layout_features=["kern", "mark", "mkmk", "ccmp", "locl"], name_IDs=[0, 1, 2, 3, 4, 5, 6, 13, 14], hinting=True, notdef_outline=True)
    cutter = subset.Subsetter(options)
    cutter.populate(unicodes=letters)
    cutter.subset(font)
    if "STAT" in font:
        del font["STAT"]
    for record in list(font["name"].names):
        if record.nameID in (16, 17, 21, 22, 25):
            font["name"].removeNames(nameID=record.nameID)
    for name_id, value in {1: name, 2: "Regular", 3: name, 4: name, 6: name.replace(" ", "")}.items():
        font["name"].removeNames(nameID=name_id)
        font["name"].setName(value, name_id, 3, 1, 0x409)
    # A plain regular of its own family, so that Windows neither looks for nor makes up a bold one.
    font["OS/2"].usWeightClass = 400
    font["OS/2"].fsSelection = font["OS/2"].fsSelection & ~0b100001 | 0b1000000
    font["head"].macStyle = 0
    font.save(OUT + name.replace(" ", "") + ".ttf")


cut("BricolageGrotesque.ttf", {"opsz": 48, "wght": 800, "wdth": 100}, "Kumo Setup Title", LETTERS)
cut("BricolageGrotesque.ttf", {"opsz": 14, "wght": 500, "wdth": 100}, "Kumo Setup Text", LETTERS)
cut("BricolageGrotesque.ttf", {"opsz": 14, "wght": 700, "wdth": 100}, "Kumo Setup Button", LETTERS)
cut("JetBrainsMono.ttf", {"wght": 400}, "Kumo Setup Number", {ord(c) for c in "0123456789% "})
