# Screenshot gallery

**Captured December 3, 2026**, from the current Windows GNU development build on Intel UHD Graphics, Vulkan driver 101.7040. All **26 PNGs are 1280×720**: 25 normal-preset captures and one low-preset storm comparison. The [capture manifest](capture-manifest.json) records arguments, hashes and source/binary fingerprints. Implementation changes were uncommitted at capture time; the manifest also identifies their subsequent source commit.

The [README preview](../../README.md#preview) uses a new 14-frame [GIF](animated-gallery.gif) assembled from these stills. Its images are resized to 800×450 with a separate caption strip; source PNGs retain the game output. It is a screenshot slideshow, not gameplay video. No generated illustration, commercial screenshot or extracted game asset is used.

Inspection cameras, `--showcase` states and the maintenance map are staged diagnostics. A screenshot capture also bypasses the ordinary first-run menu and scene sequence. The gameplay image uses the normal first-person camera and hands, but it does not establish a full manual playthrough. Explicit weather and animations continue during pipeline warmup, so their exact particle positions and time of day can vary between runs.

## Menu, camera and daylight

| Capture | Preview | Extra arguments |
| --- | --- | --- |
| [Home](menu.png) | ![Home menu](menu.png) | `--menu-preview` |
| [First-person view](gameplay.png) | ![Hands and unobstructed gameplay view](gameplay.png) | `--time 16.5` |
| [Morning](morning.png) | ![Morning house overview](morning.png) | `--overview --time 9` |
| [Afternoon](afternoon.png) | ![Afternoon house overview](afternoon.png) | `--overview --time 14` |
| [Evening](evening.png) | ![Evening house overview](evening.png) | `--overview --time 18` |
| [Night](night.png) | ![Night house overview](night.png) | `--overview --time 0` |

## House and character

| Capture | Preview | Extra arguments |
| --- | --- | --- |
| [Workshop](workshop.png) | ![Workshop tools and surfaces](workshop.png) | `--view workshop --time 14` |
| [Archive](archive.png) | ![Archive shelves and original wallpaper](archive.png) | `--view archive --time 14` |
| [Tower](tower.png) | ![Tower dial](tower.png) | `--view tower --time 14` |
| [Neighbor](neighbor.png) | ![Procedural Neighbor inside the house](neighbor.png) | `--view neighbor --time 14` |
| [Kitchen](kitchen-active.png) | ![Active kitchen fixtures](kitchen-active.png) | `--view kitchen --showcase --time 14` |
| [Living room](living-room-active.png) | ![Active living-room fixtures](living-room-active.png) | `--view living-room --showcase --time 14` |
| [Bathroom](bathroom-active.png) | ![Running shower and bathroom lighting](bathroom-active.png) | `--view bathroom --showcase --time 14` |
| [Gallery](gallery-active.png) | ![Gallery painting and surfaces](gallery-active.png) | `--view gallery --showcase --time 14` |

## Grounds, glazing and weather

| Capture | Preview | Extra arguments |
| --- | --- | --- |
| [Service garden](service-garden.png) | ![Garden, shed and planting beds](service-garden.png) | `--view service-garden --time 14` |
| [Garage](garage.png) | ![Garage entrance and work area](garage.png) | `--view garage --time 14` |
| [Courtyard](courtyard.png) | ![Rear courtyard and greenhouse](courtyard.png) | `--view courtyard --time 14` |
| [Equipment ownership](equipment.png) | ![Equipment storage indicators at the porch](equipment.png) | `--view equipment --showcase --time 14` |
| [Front glazing](glass.png) | ![Front-window glazing inspection](glass.png) | `--view glass --showcase --time 14` |
| [Rain](rain.png) | ![Rain and dark clouds over the house](rain.png) | `--overview --weather rain --time 14` |
| [Tornado](weather.png) | ![Distant tornado, clouds and rain](weather.png) | `--view weather --weather tornado --time 14` |
| [Low-preset storm](low-graphics.png) | ![Low-preset storm overview](low-graphics.png) | `--overview --weather storm --low-graphics --time 14` |

**Known presentation issue:** the equipment inspection stages owned/open tools, but its overview visibility gate currently hides the hand/tool meshes. That PNG shows storage ownership, not visible umbrella/lighter operation. The front-glazing view shows the pane location and does not demonstrate a completed glass strike. These captures do not close those action/motion review gates.

## Underground

| Capture | Preview | Extra arguments |
| --- | --- | --- |
| [Relay room](basement.png) | ![Underground relay room](basement.png) | `--view basement --showcase --time 14` |
| [Laboratory](basement-lab.png) | ![Underground laboratory](basement-lab.png) | `--view basement-lab --showcase --time 14` |
| [Evidence vault](basement-vault.png) | ![Underground evidence vault](basement-vault.png) | `--view basement-vault --showcase --time 14` |
| [Map and field notes](controls-and-map.png) | ![Maintenance map and optional guide](controls-and-map.png) | `--view basement --showcase --controls --time 14` |

Underground showcase opens the entrance, restores the circuits and reveals the maintenance map for inspection. Equipment ownership in showcase images is also staged. Neither is evidence of normal progression being completed.

## Reproduce a capture

Build the app first; use the [Windows environment](../BUILDING_WINDOWS.md) when applicable. From the repository root, append the relevant table arguments to this pattern:

```powershell
.\app\target\debug\hello-neighbor.exe --view bathroom --showcase --time 14 --screenshot docs/screenshots/bathroom-active.png --quiet
```

On Linux, use `./app/target/debug/hello-neighbor` with the same arguments. Every table entry also uses `--screenshot docs/screenshots/<filename>.png --quiet`. `--quiet` skips audio-device initialization, and diagnostics do not read or write player data. Movement/look and menu input are gated, but some object handlers still accept interaction keys; leave capture windows idle. The capture waits for GPU pipelines rather than taking an image after a fixed sleep. Low-preset screenshots also stay at 1280×720; ordinary low-preset windows use 960×540.

To rebuild the GIF after refreshing its PNGs, run with Python and Pillow available:

```sh
python docs/screenshots/generate-preview.py
```

The script uses the bundled Fira Sans font and writes only `animated-gallery.gif`. Update the capture date, manifest and [verification record](../POLISH_CHECKS.md) whenever the candidate changes. Screenshot review does not measure frame rate, subjective audio, animation comfort or installed-package behavior.
