"""Sinh src/styles/tokens.css tu token ShadeTube + hai theme mac dinh Volt va Giay (ADR-0029)."""

import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
TOKENS = ROOT / "assets" / "tokens"

CHROME = {"closeHover": "#C42B1C", "closeHoverFg": "#FFFFFF"}


def mix(a, percent, b="transparent"):
    return f"color-mix(in srgb, {a} {percent}%, {b})"


def override(background, surface, text, muted, accent, on_accent, glow1, glow2, k1, k2, line):
    """The Theme shown until the Settings are read. Keep in step with src/lib/theme.ts (tested there)."""
    return {
        "bg": {
            "base": background,
            "raised": surface,
            "overlay": mix(text, 6, surface),
            "sunken": mix(background, 90, "black"),
            "elevated": surface,
        },
        "fg": {
            "primary": text,
            "secondary": muted,
            "tertiary": mix(muted, 70, background),
            "disabled": mix(muted, 55, background),
            "inverse": background,
        },
        "hairline": {
            "subtle": mix(text, 11),
            "default": mix(text, 14),
            "strong": mix(text, 24),
            "control": mix(text, 24),
        },
        "overlay": {
            "hover": mix(text, 8),
            "pressed": mix(text, 14),
            "selected": mix(text, 9),
            "scrim": mix(background, 72),
            "scrimHeavy": mix(background, 80),
        },
        "accent": {
            "base": accent,
            "line": line,
            # readable as text on the pointed-at row of a menu, see menuAccent in theme.ts
            "menu": accent,
            "onAccent": on_accent,
            "hover": mix(accent, 88, "white"),
            "pressed": mix(accent, 88, "black"),
            "muted": mix(accent, 60, "black"),
            "subtle": mix(accent, 45, "black"),
            "glowRgba": mix(accent, 18),
            "tint06": mix(accent, 6),
            "tint12": mix(accent, 10),
            "tint25": mix(accent, 25),
            "bufferedRgba": mix(accent, 25),
            "headerWash": mix(accent, 10),
        },
        "skeleton": {"base": mix(text, 9), "shine": mix(text, 14)},
        "chrome": {"captionHover": mix(text, 8), **CHROME},
        "glow": {"1": mix(glow1, k1), "2": mix(glow2, k2)},
    }


VOLT = override("#0C0B0A", "#1A1815", "#F3EDE4", "#aaa297", "#DDFF47", "#0F0D0B", "#A9CC1E", "#3E6B2A", 33, 26, "#DDFF47")
PAPER = override("#F6F1E9", "#FFFFFF", "#1C1813", "#665d51", "#4F6300", "#FFFFFF", "#CDE25A", "#F2C08A", 50, 40, "#6f8b00")


def merge(base, override):
    out = json.loads(json.dumps(base))
    for section, values in override.items():
        out["color"].setdefault(section, {}).update(values)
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
        "glow",
    ):
        for key, value in tokens["color"][section].items():
            if key in ("name", "note"):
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
        VOLT,
    )
    light = merge(
        json.loads((TOKENS / "tokens.light.json").read_text(encoding="utf-8")),
        PAPER,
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
