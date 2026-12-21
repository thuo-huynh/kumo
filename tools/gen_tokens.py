"""Sinh src/styles/tokens.css tu token ShadeTube + palette Night-sky cua Kumo."""

import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
TOKENS = ROOT / "assets" / "tokens"

DARK_OVERRIDE = {
    "bg": {
        "base": "#0B0E12",
        "raised": "#13171D",
        "overlay": "#1C222B",
        "sunken": "#07090C",
        "elevated": "#242B36",
    },
    "fg": {
        "primary": "#EAF1F8",
        "secondary": "#9AA7B6",
        "tertiary": "#667382",
        "disabled": "#45505C",
        "inverse": "#0B0E12",
    },
    "hairline": {
        "subtle": "rgba(234,241,248,0.06)",
        "default": "rgba(234,241,248,0.10)",
        "strong": "rgba(234,241,248,0.16)",
        "control": "rgba(234,241,248,0.20)",
    },
    "overlay": {
        "hover": "rgba(234,241,248,0.05)",
        "pressed": "rgba(234,241,248,0.09)",
        "selected": "rgba(234,241,248,0.06)",
        "scrim": "rgba(11,14,18,0.55)",
        "scrimHeavy": "rgba(11,14,18,0.80)",
    },
    "accent": {
        "name": "Sky",
        "base": "#7CD4FF",
        "onAccent": "#06121B",
        "hover": "#9BE0FF",
        "pressed": "#55C2F5",
        "muted": "#3E7F9E",
        "subtle": "#2B5B72",
        "glowRgba": "rgba(124,212,255,0.18)",
        "tint06": "rgba(124,212,255,0.06)",
        "tint12": "rgba(124,212,255,0.12)",
        "tint25": "rgba(124,212,255,0.25)",
        "bufferedRgba": "rgba(124,212,255,0.25)",
        "headerWash": "rgba(124,212,255,0.10)",
    },
    "skeleton": {"base": "rgba(234,241,248,0.06)", "shine": "rgba(234,241,248,0.12)"},
    "chrome": {
        "captionHover": "rgba(234,241,248,0.08)",
        "closeHover": "#C42B1C",
        "closeHoverFg": "#FFFFFF",
    },
}

LIGHT_OVERRIDE = {
    "bg": {
        "base": "#F2F6FA",
        "raised": "#FAFCFE",
        "overlay": "#FFFFFF",
        "sunken": "#E7EEF5",
        "elevated": "#FFFFFF",
    },
    "fg": {
        "primary": "#0D131A",
        "secondary": "#4E5C6B",
        "tertiary": "#7C8A99",
        "disabled": "#AEBAC6",
        "inverse": "#F3F7FB",
    },
    "hairline": {
        "subtle": "rgba(13,19,26,0.06)",
        "default": "rgba(13,19,26,0.10)",
        "strong": "rgba(13,19,26,0.16)",
        "control": "rgba(13,19,26,0.22)",
    },
    "overlay": {
        "hover": "rgba(13,19,26,0.05)",
        "pressed": "rgba(13,19,26,0.09)",
        "selected": "rgba(13,19,26,0.06)",
        "scrim": "rgba(242,246,250,0.55)",
        "scrimHeavy": "rgba(242,246,250,0.85)",
    },
    "accent": {
        "name": "Sky light",
        "base": "#0B8AD0",
        "onAccent": "#FFFFFF",
        "hover": "#129DE6",
        "pressed": "#0872AE",
        "muted": "#2F6C8C",
        "subtle": "#234F66",
        "glowRgba": "rgba(11,138,208,0.18)",
        "tint06": "rgba(11,138,208,0.06)",
        "tint12": "rgba(11,138,208,0.12)",
        "tint25": "rgba(11,138,208,0.25)",
        "bufferedRgba": "rgba(11,138,208,0.25)",
        "headerWash": "rgba(11,138,208,0.10)",
    },
    "skeleton": {"base": "rgba(13,19,26,0.06)", "shine": "rgba(13,19,26,0.12)"},
    "chrome": {
        "captionHover": "rgba(13,19,26,0.08)",
        "closeHover": "#C42B1C",
        "closeHoverFg": "#FFFFFF",
    },
}


def merge(base, override):
    out = json.loads(json.dumps(base))
    for section, values in override.items():
        out["color"][section].update(values)
    return out


def kebab(name):
    return "".join("-" + c.lower() if c.isupper() else c for c in name)


def emit_colors(tokens):
    lines = []
    for section in (
        "bg",
        "fg",
        "hairline",
        "overlay",
        "accent",
        "status",
        "skeleton",
        "chrome",
    ):
        for key, value in tokens["color"][section].items():
            if key == "name":
                continue
            lines.append(f"  --k-{section}-{kebab(key)}: {value};")
    return lines


def emit_static(tokens):
    lines = []
    for name, family in tokens["typography"]["families"].items():
        lines.append(f'  --k-font-{name}: "{family}", system-ui, sans-serif;')
    for name, spec in tokens["typography"]["scale"].items():
        lines.append(f"  --k-text-{kebab(name)}-size: {spec['size']}px;")
        lines.append(f"  --k-text-{kebab(name)}-weight: {spec['weight']};")
        lines.append(f"  --k-text-{kebab(name)}-lh: {spec['lineHeight']};")
        lines.append(f"  --k-text-{kebab(name)}-tracking: {spec.get('tracking', 0)}em;")
    for key, value in tokens["spacing"].items():
        if isinstance(value, (int, float)):
            lines.append(f"  --k-space-{kebab(key)}: {value}px;")
    for key, value in tokens["radius"].items():
        lines.append(f"  --k-radius-{kebab(key)}: {value}px;")
    for name, value in tokens["motion"]["duration"].items():
        lines.append(f"  --k-duration-{kebab(name)}: {value}ms;")
    for name, value in tokens["motion"]["easing"].items():
        lines.append(f"  --k-ease-{kebab(name)}: {value};")
    for name, value in tokens["opacity"].items():
        lines.append(f"  --k-opacity-{kebab(name)}: {value};")
    for name, spec in tokens["sizes"].items():
        if isinstance(spec, dict):
            for key, value in spec.items():
                if isinstance(value, (int, float)):
                    lines.append(f"  --k-size-{kebab(name)}-{kebab(key)}: {value}px;")
        elif isinstance(spec, (int, float)):
            lines.append(f"  --k-size-{kebab(name)}: {spec}px;")
    return lines


def main():
    dark = merge(
        json.loads((TOKENS / "tokens.dark.json").read_text(encoding="utf-8")),
        DARK_OVERRIDE,
    )
    light = merge(
        json.loads((TOKENS / "tokens.light.json").read_text(encoding="utf-8")),
        LIGHT_OVERRIDE,
    )
    parts = [
        "/* Sinh tu dong boi tools/gen_tokens.py — khong sua tay. */",
        ":root {",
        *emit_colors(dark),
        *emit_static(dark),
        "  color-scheme: dark;",
        "}",
        "",
        ':root[data-theme="light"] {',
        *emit_colors(light),
        "  color-scheme: light;",
        "}",
        "",
    ]
    out = ROOT / "src" / "styles" / "tokens.css"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(parts), encoding="utf-8", newline="\n")
    print(f"wrote {out} ({len(parts)} lines)")


if __name__ == "__main__":
    main()
