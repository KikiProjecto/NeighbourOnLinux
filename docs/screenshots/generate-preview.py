"""Rebuild the README slideshow from the reviewed PNGs (requires Pillow)."""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


SHOTS = Path(__file__).resolve().parent
ROOT = SHOTS.parents[1]
FRAMES = [
    ("morning", "The impossible house · morning"),
    ("menu", "Home · New Game, Load Game and Settings"),
    ("gameplay", "First-person play · hands and a quiet HUD"),
    ("service-garden", "Service grounds · garden and potting shed"),
    ("garage", "Garage · workbench and roof route"),
    ("kitchen-active", "Kitchen · staged household fixtures"),
    ("bathroom-active", "Bathroom · running shower and warm light"),
    ("neighbor", "The Neighbor · original procedural character"),
    ("rain", "Rain · gathering clouds over the house"),
    ("weather", "Storm · distant non-destructive tornado"),
    ("night", "Night · a separate day/night cycle"),
    ("basement", "Below the house · maintenance labyrinth"),
    ("basement-lab", "Underground · laboratory and circuit route"),
    ("controls-and-map", "Maintenance map · staged circuits and field notes"),
]


def main():
    font = ImageFont.truetype(str(ROOT / "app/assets/fonts/FiraSans-Medium.ttf"), 18)
    frames = []
    for index, (name, caption) in enumerate(FRAMES, start=1):
        with Image.open(SHOTS / f"{name}.png") as original:
            if original.size != (1280, 720):
                raise ValueError(f"{name}: expected a 1280×720 capture, got {original.size}")
            shot = original.convert("RGB").resize((800, 450), Image.Resampling.LANCZOS)
        frame = Image.new("RGB", (800, 494), "#111c23")
        frame.paste(shot, (0, 0))
        draw = ImageDraw.Draw(frame)
        draw.rectangle((0, 450, 799, 452), fill="#c27e47")
        draw.text((16, 462), caption, font=font, fill="#ede6d6")
        draw.text((735, 462), f"{index:02}/{len(FRAMES):02}", font=font, fill="#b5bcb9")
        frames.append(frame.quantize(colors=192, method=Image.Quantize.MEDIANCUT))
    output = SHOTS / "animated-gallery.gif"
    frames[0].save(
        output,
        save_all=True,
        append_images=frames[1:],
        duration=2400,
        loop=0,
        disposal=2,
        optimize=False,
    )
    print(f"Wrote {output.name}: {len(frames)} frames, 800×494, {output.stat().st_size:,} bytes")


if __name__ == "__main__":
    main()
