#!/usr/bin/env python3
"""The text rules every Synevyr file and reply is held to, defined once.

check_write.py applies them to what a tool writes and check_reply.py to what Claude says, so a
rule tightened here tightens both. This file has to name what it bans, which is why check_write.py
exempts the hooks folder.
"""
import colorsys
import math
import re

EM_DASH = "—"
BANNED = re.compile(r"\b(real|actually)\b", re.I)
# The emoji blocks, flags, and the clock and media emojis in Miscellaneous Technical. The rest of
# that block (the command and return keys) is plain text in key documentation.
EMOJI = re.compile(
    "[\U0001F300-\U0001FAFF\U00002600-\U000027BF\U0001F000-\U0001F0FF\U0001F1E6-\U0001F1FF"
    "⬀-⯿️⌚⌛⌨⏏⏩-⏳⏸-⏺]"
)
BRITISH = re.compile(
    r"\b(organis\w*|centre|centres|behaviour\w*|programme\w*|colour\w*|catalogue\w*|"
    r"travelling|travelled|licence|defence|analyse[ds]?|analysing|recognise\w*|"
    r"authorise\w*|customise\w*|optimise\w*|realise\w*|prioritise\w*|categorise\w*|"
    r"\w{3,}isation)\b",
    re.I,
)
# From the tone standard: filler, hollow intensifiers and marketing-speak.
AI_TELLS = re.compile(
    r"\b(seamless(ly)?|robust|leverag\w*|unlock\w*|elevat\w*|supercharg\w*|delv\w*|"
    r"game[- ]chang\w*|cutting[- ]edge|revolutionary|world[- ]class|in plain english|"
    r"simply put|let'?s dive in|here'?s the thing|needless to say|at the end of the day|"
    r"look no further|in the realm of|navigate the landscape)\b",
    re.I,
)
# A quoted or backticked span names a word rather than using it, as a style guide must.
QUOTED = re.compile(r"`[^`\n]*`|\"[^\"\n]*\"|“[^”\n]*”")
FENCE = re.compile(r"^\s*(```|~~~)")

# Utility classes, Carpathian's purple aliases, and every CSS color keyword whose value falls in
# PURPLE_HUE (slateblue and mediumvioletred sit just outside it).
PURPLE_CLASS = re.compile(
    r"\b(purple|violet|fuchsia|magenta|indigo|orchid|plum|thistle|rebeccapurple|blueviolet|"
    r"darkmagenta|darkorchid|darkviolet|mediumorchid|mediumpurple)\b|\btext-ai\b|\bbg-ai\b",
    re.I,
)
_SEP = r"(?:\s*,\s*|\s+)"
_NUM = r"\d+(?:\.\d+)?"
COLOR_LITERAL = re.compile(
    r"#(?:[0-9a-fA-F]{8}|[0-9a-fA-F]{6}|[0-9a-fA-F]{3,4})\b|"
    rf"rgba?\(\s*\d{{1,3}}{_SEP}\d{{1,3}}{_SEP}\d{{1,3}}|"
    rf"hsla?\(\s*{_NUM}(?:deg)?(?:{_SEP}{_NUM}%?){{0,2}}|"
    rf"oklch\(\s*{_NUM}%?\s+{_NUM}%?\s+{_NUM}",
    re.I,
)
GLASS = re.compile(r"backdrop-(filter|blur)|\bglass\w*|frosted|\bfrost\b", re.I)
GRADIENT = re.compile(r"gradient", re.I)

# Purple is the hue band from blue-violet to magenta. Carpathian's pink sits past it, at 338.
PURPLE_HUE = (250.0, 320.0)
PURPLE_MIN_SATURATION = 0.2
PURPLE_LIGHTNESS = (0.08, 0.95)


def _hex_rgb(token):
    digits = token.lstrip("#")
    if len(digits) in (3, 4):
        digits = "".join(c * 2 for c in digits[:3])
    return tuple(int(digits[i:i + 2], 16) for i in (0, 2, 4))


def _oklch_rgb(token):
    """0-255 sRGB of an oklch() literal, clipped to the gamut, by the published OKLab matrices."""
    light, chroma, hue = re.findall(r"\d+(?:\.\d+)?%?", token)[:3]
    light = float(light.rstrip("%")) / 100 if light.endswith("%") else float(light)
    # In CSS, 100% chroma is 0.4.
    chroma = float(chroma.rstrip("%")) * 0.004 if chroma.endswith("%") else float(chroma)
    a, b = chroma * math.cos(math.radians(float(hue))), chroma * math.sin(math.radians(float(hue)))
    lms = [(light + 0.3963377774 * a + 0.2158037573 * b) ** 3,
           (light - 0.1055613458 * a - 0.0638541728 * b) ** 3,
           (light - 0.0894841775 * a - 1.2914855480 * b) ** 3]
    matrix = [(4.0767416621, -3.3077115913, 0.2309699292),
              (-1.2684380046, 2.6097574011, -0.3413193965),
              (-0.0041960863, -0.7034186147, 1.7076147010)]
    out = []
    for row in matrix:
        c = min(max(sum(k * v for k, v in zip(row, lms)), 0.0), 1.0)
        out.append(255 * (12.92 * c if c <= 0.0031308 else 1.055 * c ** (1 / 2.4) - 0.055))
    return out


def _hue_of(token):
    """(hue in degrees, lightness, saturation) of a color literal, or None if unparsable."""
    lower = token.lower()
    try:
        if token.startswith("#"):
            r, g, b = _hex_rgb(token)
        elif lower.startswith("rgb"):
            r, g, b = (int(n) for n in re.findall(r"\d{1,3}", token)[:3])
        elif lower.startswith("oklch"):
            r, g, b = _oklch_rgb(token)
        else:
            # hsl() states hue first; a missing saturation or lightness counts as vivid.
            hue, *rest = (float(n) for n in re.findall(r"\d+(?:\.\d+)?", token))
            sat, light = (rest + [100.0, 50.0][len(rest):])[:2]
            return hue % 360, light / 100, sat / 100
    except (ValueError, IndexError):
        return None
    hue, light, sat = colorsys.rgb_to_hls(r / 255, g / 255, b / 255)
    return hue * 360, light, sat


def is_purple(token):
    found = _hue_of(token)
    if not found:
        return False
    hue, light, sat = found
    return (PURPLE_HUE[0] <= hue <= PURPLE_HUE[1] and sat >= PURPLE_MIN_SATURATION
            and PURPLE_LIGHTNESS[0] <= light <= PURPLE_LIGHTNESS[1])


def purple_hits(text):
    """(line number, line) for every purple color literal or purple utility class."""
    out = []
    for n, line in enumerate(text.splitlines(), 1):
        literals = [m.group(0) for m in COLOR_LITERAL.finditer(line)]
        if any(is_purple(t) for t in literals) or PURPLE_CLASS.search(line):
            out.append((n, line.strip()[:90]))
    return out


def line_hits(text, pattern, lines=None):
    """(line number, line) where pattern matches; `lines` limits the search to those numbers."""
    out = []
    for n, line in enumerate(text.splitlines(), 1):
        if lines is not None and n not in lines:
            continue
        if pattern.search(line):
            out.append((n, line.strip()[:90]))
    return out


def prose_line_numbers(path, text):
    """Lines that are prose a reader reads: markdown outside code fences, Rust doc comments."""
    numbers = set()
    in_fence = False
    for n, line in enumerate(text.splitlines(), 1):
        if path.endswith(".md"):
            if FENCE.match(line):
                in_fence = not in_fence
                continue
            if not in_fence:
                numbers.add(n)
        elif path.endswith(".rs") and re.match(r"\s*//[/!]", line):
            numbers.add(n)
    return numbers


def unquoted(text):
    """The text with quoted and backticked spans blanked, line numbers kept."""
    return QUOTED.sub("", text)


def copy_violations(path, text):
    """[(rule, hits)] for the writing rules, applied to the prose lines of `text`."""
    prose = prose_line_numbers(path, text)
    plain = unquoted(text)
    checks = [
        ("No em dashes anywhere. Use a comma, a colon, parentheses or two sentences.",
         line_hits(text, re.compile(EM_DASH))),
        ("No emojis.", line_hits(text, EMOJI)),
        ('Never the words "real" or "actually". Rephrase.', line_hits(plain, BANNED, prose)),
        ("British spelling. Use American English.", line_hits(plain, BRITISH, prose)),
        ("Filler or marketing-speak from the tone standard. Cut it or say the concrete thing.",
         line_hits(plain, AI_TELLS, prose)),
    ]
    return [(rule, hits) for rule, hits in checks if hits]
