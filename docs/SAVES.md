# Checkpoints and settings

Normal desktop launches open the main menu. New Game starts a fresh attempt. Load Game is enabled when the local checkpoint passes validation. Pause includes Save Game; returning to the main menu or quitting also requests a save for a started exploring run. Owned-item, house, underground and secret progress changes, plus a twenty-second interval, make automatic checkpoints eligible during active exploration. Fixture/equipment switches, glass and weather are captured on the next interval or explicit save; they are not part of the progress-change fingerprint. Scenes and terminal outcomes block checkpoint writes. Automatic progression saving becomes eligible again after a scene releases gameplay; a one-shot `SaveRequests.save` received during a scene is not queued for later.

Checkpoints contain owned tools and keys, umbrella/lighter switch state, household controls, broken front-window glass, weather mode and cycle state, house gates and machines, basement circuits and map knowledge, the optional ventilation puzzle, flashlight state, world time, and the last safe grounded player position. Loading resets the Neighbor to patrol and loose objects to their authored homes; a carried ECS entity is never serialized. Carrying a loose object stows the umbrella and lighter before checkpoint capture. Household fixtures restore their active state and dial setting using authored piece indices. Temporary phone/bell ringing, glass shards, lightning flashes, and queued thunder are cleared. Animation poses settle to the restored state and bind to the loaded attempt. A fresh attempt resets glass and weather using the launch weather mode. Checkpoints clear every loose object's starting bounds and the Neighbor's return point, and cannot depend on standing on a movable object. Capture and ending screens do not overwrite an earlier playable checkpoint.

The saved pose includes yaw, pitch and crouch state. Its body must clear static geometry and the saved glass/door overlay, have static footing and stay at least 3.5 m from the Neighbor's spawn. Actual loose-object homes are checked before accepting or restoring it. If the current player is airborne or unsafe, saving retains the preceding safe pose while recording current progress and clock; it does not preserve an exact mid-jump or carried-object snapshot. Loading starts a new Exploring attempt with zero player velocity, clears capture memory, closes the map and suppresses all scene cues, including later storm arrival. New Game resets day/hour to launch settings; terminal retry preserves the running clock and capture memory while resetting puzzles, objects, glass and weather.

Audio category volumes, mouse sensitivity, inverted look, and reduced motion are stored separately in `preferences.json`. A new game keeps these preferences. Explicit command-line settings take precedence for that launch.

The data directory is selected in this order:

1. `--data-dir DIRECTORY`.
2. `NEIGHBOUR_DATA_DIR`.
3. Windows: `%LOCALAPPDATA%\NeighbourOnLinux`.
4. Linux: `$XDG_DATA_HOME/NeighbourOnLinux`, falling back to `$HOME/.local/share/NeighbourOnLinux`. Flatpak supplies its own sandboxed XDG directory.

The game writes `save.json` and `preferences.json` locally. Each versioned JSON document is written to a unique temporary file, flushed, then renamed over the previous document. An interrupted temporary file is ignored. Reads are bounded to 128 KiB; missing, malformed, oversized, unsupported-version, inconsistent-progress, and blocked-checkpoint files do not load. The format remains version 1: older version 1 checkpoints can omit lighter ownership, equipment, fixtures, glass, and weather. Omitted equipment switches default to closed/off, omitted fixtures use startup defaults, glass is intact, and weather starts clear at the beginning of its dynamic cycle. Repeated/unknown fixture or glass IDs, invalid dials or weather values, and active equipment without ownership are rejected before a running game changes or its attempt advances. An unreadable checkpoint remains untouched until a valid run is explicitly started and saved. Failed automatic writes use a ten-second retry delay and expose an error in `SaveStatus`; successful writes are not assumed when storage fails.

Fixture and glass IDs are indices into the authored house pieces. Reordering or replacing those pieces between builds can invalidate a checkpoint or apply state to a different piece that still passes validation. Durable compatibility across map revisions would require stable authored IDs and an explicit migration policy. The current format preserves progress checkpoints with the reset behavior described above.

Screenshot, inspection, overview, frame-limited smoke, menu preview, and encounter-profile runs neither read nor write player saves or preferences. `--self-test` exits before persistence initializes. Use `--menu-preview --screenshot FILE.png` to inspect the title screen without creating player data.

Save/load and validation fixtures are included in the verified Windows GNU suite;
see [POLISH_CHECKS.md](POLISH_CHECKS.md) for dated results. Current Linux/Flatpak
storage and packaging behavior still needs platform validation. A successful
checkpoint test does not establish durable compatibility across map revisions.
