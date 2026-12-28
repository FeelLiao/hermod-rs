"""Regenerate the white Hermod mark on transparent adaptive layers (Pillow)."""
from pathlib import Path
from PIL import Image, ImageChops

gui = Path(__file__).resolve().parents[1]
source = Image.open(gui / 'icon-source.png').convert('RGBA')
# Red is zero in the brand green, so it preserves the white mark's antialiasing.
mask = ImageChops.multiply(source.getchannel('R'), source.getchannel('A'))
for density, size in [('mdpi', 108), ('hdpi', 162), ('xhdpi', 216), ('xxhdpi', 324), ('xxxhdpi', 432)]:
    # The entire design fits the central 66 dp circle on the 108 dp canvas.
    edge = round(size * 0.64 / 2) * 2
    layer = Image.new('RGBA', (size, size), (255, 255, 255, 0))
    alpha = Image.new('L', layer.size)
    alpha.paste(mask.resize((edge, edge), Image.Resampling.LANCZOS), ((size-edge)//2,)*2)
    layer.putalpha(alpha)
    layer.save(gui / f'src-tauri/icons/android/mipmap-{density}/ic_launcher_foreground.png', optimize=True)
