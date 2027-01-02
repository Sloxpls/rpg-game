# Asset sources

Where every file under `assets/` comes from and whether it may be given to others. `tools/check-assets.ps1` fails when an asset is missing here or a row matches nothing, and CI runs it. Add a row in the same commit as the asset.

Write only what you can prove: a link, a license name, or "own work" from the person who made it. Otherwise write **Unknown**. Settle every row that is not **Clear** before the game is released or shared outside the team.

| Files | What and from where | License | Status |
| --- | --- | --- | --- |
| `assets/audio/snowmobile/*` | Five engine clips, cut by [extract-spitfire-audio.ps1](../tools/extract-spitfire-audio.ps1) from two YouTube videos: [starting and idling](https://youtu.be/ImBTFZLv7_w), [middle and full speed](https://www.youtube.com/watch?v=-I7yVpqef58). Commit `b9761c9`. | None found | **Not cleared.** Ask the makers of the videos, or record or buy other sounds. |
| `assets/audio/spitfire_tuned/*` | The clips above after [processing](SPITFIRE_AUDIO.md). The start still plays, and the loops when the newer engine sound is off. | As above | **Not cleared** |
| `assets/audio/spitfire_hybrid/*` | Idle, middle and full speed for the newer engine sound, built into the program. The commit does not say what they were made from. Commit `3e646a4`. | Unknown | **Open.** Ask the person who added them, above all whether they come from the clips above. |
| `assets/audio/korp800/*` | Start, idle, middle, full speed and a transition for the Korp 850. The commit does not say what they were made from. Commit `75c75e9`. | Unknown | **Open.** Ask the person who added them. |
| `assets/audio/processed/*` | Older versions of the engine clips, unused. Commit `b9761c9`. | As above | **Not cleared.** Can be deleted. |
| `assets/audio/music/*` | Menu music. The file says "made with suno", an AI music service, on 2027-01-02. Commit `3ed3079`. | Terms of Suno | **Open.** The person who made it has to check what their plan allows. |
| `assets/models/spitfire_340.glb` | Snowmobile, exported from Blender. The scene is named "John Deere Spitfire 340, 1978". Commit `09f98ec`. | Unknown | **Open.** Confirm who made it. It copies a real machine, so check the use of its name, colors and shape. |
| `assets/models/winter_valley_rider.glb` | Original Winter Valley rider exported from [the Blender source](../art/characters/winter_valley_rider.blend). | Own work | **Clear** |
| `assets/models/saga_440.glb` | Snowmobile, exported from Blender, scene "Winter Valley / Snowmobile studio". Commit `d61bedd`. | Unknown | **Open.** Confirm that it is own work. |
| `assets/models/fjell_600.glb` | As above | Unknown | **Open** |
| `assets/models/korp_850.glb` | As above | Unknown | **Open** |
| `assets/shared/models/reindeer.glb` | Reindeer, exported from Blender. Commit `67b042c`. | Unknown | **Open.** Confirm who made it. |
| `assets/shared/textures/color/*` | Snow and slate pictures. The files name no source. Commit `71a2ce5`. Only the `winter` test area and the debug console use them. | Unknown | **Open.** Confirm where they come from. |
| `assets/shared/materials/*` | Material settings written in this repository | Own work | **Clear** |
| `assets/materials/*` | As above | Own work | **Clear** |
| `games/*/assets/materials/*` | As above | Own work | **Clear** |
| `assets/shaders/*` | Shaders written in this repository | Own work | **Clear** |

Everything else is made by the program itself: terrain, trees, houses, snow and ice, the fallback snowmobile, the player and the item icons. Texts use the font that comes with Bevy, a part of Fira Mono under the SIL Open Font License 1.1.

The repository has no license file, so others may not use its code or its own assets without asking.
