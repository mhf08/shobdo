"""Shows the pictures of the last "try" on the page of the run, readable without signing in.

GitHub shows at most 10 notes for each step and cuts long ones, so one small picture of all pages is
shown in pieces: "sheet.py make <light or dark>", then "sheet.py show 0", "show 1" and so on.
"""
import base64, pathlib, sys

SHOTS = pathlib.Path("target/mac/shots")
SHEET, PIECE, ROOM = SHOTS / "sheet.avif", 3900, 40 * 3900 * 3 // 4

if sys.argv[1] == "show":
    text, first = base64.b64encode(SHEET.read_bytes()).decode(), int(sys.argv[2]) * 10
    for n in range(first, min(first + 10, -(-len(text) // PIECE))):
        print(f"::notice title=sheet.avif {n}::{text[n * PIECE:(n + 1) * PIECE]}")
    sys.exit()

from PIL import Image

pages = {
    "light": ["light-Welcome", "light-Settings", "light-Words", "light-Guide-Start", "light-Guide-Keys", "light-Guide-Words"],
    "dark": ["dark-Settings", "dark-About", "dark-Words", "dark-Guide-Letters", "dark-Guide-Signs", "dark-Guide-Help"],
}[sys.argv[2]]
pictures = [Image.open(SHOTS / f"{p}.png").convert("RGB").resize((962, 819), Image.LANCZOS) for p in pages]
for name in ("installed.png", "asked.png"):
    if (SHOTS / name).exists():
        screen = Image.open(SHOTS / name).convert("RGB")
        screen.thumbnail((962, 819))
        pictures.append(screen)
sheet = Image.new("RGB", (1934, 4 * 829), "grey")
for i, picture in enumerate(pictures):
    sheet.paste(picture, (i % 2 * 972, i // 2 * 829))
for quality in range(60, 10, -5):
    sheet.save(SHEET, quality=quality)
    if SHEET.stat().st_size < ROOM:
        break
print("quality", quality, SHEET.stat().st_size)
