# Winter Valley

Explore a streamed winter landscape on foot or on a snowmobile, alone or with friends in a private session. Two standalone prototypes share its Bevy engine and have their own startup, controls and content.

**For contributors** · [Current architecture](docs/ARCHITECTURE.md) · [Where to make changes](docs/MODULES.md) · [Roadmap](docs/ROADMAP.md)

## Run Winter Valley

Install stable Rust and the native build tools listed in [Development](docs/DEVELOPMENT.md#setup). On Windows, double-click [Start-RPG.bat](Start-RPG.bat) to build and play the optimized version. From a terminal, run this command in the project root.

```sh
cargo run --release --locked -p game_app
```

The first release build can take several minutes. Cargo reuses the build on later launches. Press **F1** during play to check FPS and GPU time. For quick development builds, use `cargo run -p game_app`. Compare FPS in release builds with the same scene, resolution and VSync setting.

In **Winter Valley**, click **Singleplayer** or use the arrow keys and Enter. **Esc** during play asks whether you want to leave: **Resume**, **Main Menu** or **Quit Game**. Press **Esc** again to go on playing. The game keeps running behind the question. Gear and money are saved, but you start at the camp next time. If the backpack or the debug console is open, Esc closes that first. **Quit** exits the game.

## Open the developer portal

Double-click [Start-Dev-Portal.bat](Start-Dev-Portal.bat) on Windows. Select **Winter Valley**, **RPG Courtyard** or **Snowmobile Test Course**. Choose **Singleplayer**, or select **Multiplayer** and choose **Host private game** or **Join private game**. Each game opens in its own window, so the portal can start both sides of a local test.

In the host window, copy the invitation. Open the **same game** as a guest, paste the invitation, and start from the host lobby. Keep the invite private. Closing or leaving the game ends that test. The developer portal requires PowerShell 7 and Cargo. The first builds may take a few minutes.

## Run the standalone prototypes

| App | Launch from the workspace root | Controls |
| --- | --- | --- |
| RPG Courtyard | `cargo run --locked -p game_rpg` | W/S walk, A/D turn, Shift run, Space jump, E pick up |
| Snowmobile Test Course | `cargo run --locked -p game_snowmobile` | W/S accelerate or reverse, A/D steer, Space brake, E pick up |

Each command opens its game's mode menu. Press Esc during play to return to the menu, or close the window to quit. The courtyard exercises walking and collision, and a humming rune stone to pick up. The snowmobile course exercises throttle, braking and steering with the current kinematic capsule, and a fuel can to find by its beeping. The stone and the can are only there in singleplayer. See the [standalone verification commands](docs/DEVELOPMENT.md#standalone-apps).

## Private multiplayer

1. Select **Host Game** and wait for the private session to start.
2. Select **Copy Invite** and send the code privately to your friend. The bearer invitation contains the host's public endpoint address and a temporary token, valid for 15 minutes.
3. Your friend copies the code, opens **Join Game** and selects **Paste & Connect** (or Ctrl+V).
4. Both sides show the private lobby and connected players. The host selects **Start Game** and everyone enters Winter Valley. Up to eight players (including the host) can join, including after the game starts.
5. Everyone starts on a snowmobile. Drive, park and walk with the usual controls. You can take any free snowmobile. Every player has their own camera. **Esc** asks before it disconnects a guest or, for the host, ends the game for everyone.
6. If a guest loses the connection, the game tries to get it back for a minute. The guest keeps the same place, snowmobile and pack.

Iroh tries direct encrypted connectivity or uses its default public relays. No VPN installation or manual router configuration is needed by the protocol. If the relay is unavailable, the host displays a direct-only warning; remote reachability then depends on the network. The host automatically replaces the code every 15 minutes. If it expires, select **Copy Invite** again and send the new code privately. Connected players stay in the session. Walking, jumping and crouching are simulated by the host. Each snowmobile is simulated by its driver's computer, so steering responds at once. The host decides who rides which machine. A machine stays where it is when its driver leaves the game. A guest who returns to the same host gets their gear, money and sleds back. Loose physics props are not shared between players. Direct local connections and the public relay are verified on one computer. A recorded test between two separate networks remains. See [network verification](docs/DEVELOPMENT.md#network-verification).

## Settings

Select **Settings** in the main menu. Choose a line with the arrows or the mouse and press **Enter** or click.

- **Graphics** is Low, Medium, High or Ultra. Lower ones help a slow graphics card. See the [measurements](docs/PERFORMANCE.md#graphics-presets). **Custom** means that `config/window.ron` was edited by hand.
- **Fullscreen** and **VSync** change at once. VSync limits the frame rate to your monitor and prevents torn pictures.
- **Interface** sets the size of texts and panels. It goes through 80, 100, 125 and 150 %. A small window limits it, so that every screen still fits. The line shows the size in use.
- **Mouse speed** is 50 to 200 % of the normal speed. It also counts for steering with the mouse.
- **Field of view** is 50 to 90 degrees from top to bottom. A higher value shows more at once and makes everything smaller.
- **Keys** opens a page where each control waits for the next key you press. **Esc** cancels. If another control had that key, the two swap. Keys with a fixed use, such as **I**, **F**, **M**, **Enter** and **1–9**, cannot be chosen. Keys go by their place on a US keyboard.
- **Reset keys** on the same page brings the shipped keys back.

All settings and volumes are saved at once in `preferences/` on your computer. Worlds are in `saves/`, so you can copy or delete either without the other. The other texts here name the shipped keys.

## Playing Winter Valley

Winter Valley starts at sunrise. The sun crosses the sky over 30 minutes of play, then the stars appear and the moon crosses over the next 15 minutes. The cycle repeats, with changing light and haze at dawn and dusk. In multiplayer, everyone follows the host’s sky clock, including players who join after sunrise.

The snowmobile headlight comes on when you mount. It lights the ground ahead at a stop or crawl, reaches farther as you drive faster, and returns to low beam in reverse. Stepping off switches it off.

Winter Valley starts clear, and clear weather is the most common. Light snow brings drifting flakes, and fog softens distant landmarks. A rare blizzard brings wind-driven snow and near-whiteout visibility, then clears after five to ten minutes. Weather changes blend over 15 seconds. Everyone in a private session shares the host's weather, including late joiners. Everyone in a session needs the same build of the game.

Press **I** to open the backpack. Near the woodpile or supply cache at the start, press **E** to collect or open it, or **F** when a parked sled is within reach. The nine numbered slots are always available. Press **1–9** or turn the **mouse wheel** to select a tool. Hold **Left Alt** while scrolling to zoom the camera.

- **I** releases the cursor and opens 27 backpack slots. **I** or **Esc** returns to the game.
- **O** opens the Wardrobe. Choose your jacket, headwear, pants, gloves and boots independently. The backpack slot stays empty. **O** or **Esc** closes it. Your outfit is saved on this computer, and players in a multiplayer session see your changes.
- Drag an icon onto another slot to move or swap it. Jigs and firewood stack. Dragging moves a whole stack. **Shift-click** by the supply cache transfers one item. Hover to inspect the item, condition and weight.
- The backpack and hotbar share a 30 kg limit. Only weight and free slots limit what you can carry. The cache holds 60 kg. Return to the same host to recover your slot assignments.

### Ice fishing

Take the hand auger, ice rod and one jig from the supply cache. New worlds have two rods, so a second angler only needs a rod and jig. Older saves keep their number of rods. The shop sells more. Try the lake east of camp near X 72, Z -86. Park and walk onto flat ice until the depth appears.

- Right-click either ice rod in your backpack to hold it or put it away. With the rod selected on your hotbar, left-click away from a hole to do the same. At a hole, left-click starts fishing.
- Select the hand auger and **left-click** on the ice when the green ring appears. Move more than 1.6 m from existing holes into at least 0.3 m of water. Select the ice rod and **left-click** to lower the jig and again to strike. **F** still chooses the action for you. Anyone can use a drilled hole.
- A bite takes 20 to 60 seconds. Tap **J** once just after lowering the lure for a 1 to 40 second wait. Jigging later cuts up to 20 seconds off the remaining wait. Watch the lower left corner for the orange **BITE** cue and press **F** at once. You have 0.85 to 1.4 seconds with the basic rod, depending on the species. Striking early or late misses the fish.
- Depth influences what bites. Pike prefer the shallows down to about 3.5 m and pull hard. Perch give quick taps, most often between 1.5 and 7 m. Whitefish nibble faintly and prefer deeper water. Perch and pike remain possible well below their preferred depths. All three live in the first lake.
- Brown trout prefer 2.5 to 6 m and Arctic char prefer 8 to 24 m. At a hole you see the name of the lake and which of these species is more common locally.
- Village shops sell a glow jig (usually 550 kr) that attracts trout and char and a carbon rod (usually 1,500 kr) that adds 0.45 seconds to the strike window. Working upgrades in your backpack apply automatically and replace the basic gear.
- After the strike, tap **F** or **left-click** to reel. Stay by the hole. The catch goes straight into your hand. Tap **H** to whack it with the stick. Fish below 1 kg take four pulls and one hit, fish from 1 to under 3 kg take six pulls and two hits, and larger fish take eight pulls and three hits.
- Press **K** to keep the fish or **G** to drop it at your feet. If your pack is full, the fish stays in hand. A new catch is saved only after you keep it or pick it up.
- Drag a fish out of your pack onto empty space outside the slot grids to drop it. Either player can press **B** within 2 m to pick up the nearest fish. Up to 32 fish stay on the ground for five minutes of game time or until the session ends.
- On foot, open **I** and **right-click** your fish to hold it up or put it away. You can also **left-click** with the fish selected on the quick bar. Holding it keeps its slot and weight. **Shift + right-click** in your pack permanently deletes one fish without payment.
- Walk away to stop.
- Most fish are small. Each fish takes space in the backpack. Its saved weight determines the displayed length. Holes last until the host leaves the world.

### Villages and shops

Dark green **Dense** areas on the map are thick spruce woods. Watch for low snow-capped stumps and fallen trunks across your path.

The first village lies 1.1 km north of the start, past the first lake. More villages are spread over the wilderness, usually one to two kilometres apart. The map (**M**) marks the three closest in purple and shows their names, distances and directions. Red X signs mark a packed snowmobile trail that starts at the edge of the first village and leads on to others.

Smoke rises from the chimneys. Lamps and windows light up towards the evening, and most homes go dark late at night. A few people live in each village. They walk about by day, go home in a blizzard and sleep at night.

Press **F** beside someone to talk (**E** works too, away from a sled). One person in each village knows the rumours, and the others tell you who. Each village tells of its own lake by name, 400 m to 1.1 km away, and marks it on your map with a yellow diamond. While the rumour lasts, fish in that lake tend to be longer and heavier, and holes there say **Big fish**. One huge fish lives there too, about twice the usual largest size. It bites rarely, and the first player to land it has it. Then ask again for a new rumour.

Every house has an open door and can be entered. The shop is the yellow house with a fish on its sign. Walk in, stand at the counter and press **E** (**F** if a sled is within reach) to trade with the shopkeeper.

- The shop buys fish by weight and sells equipment. **Shift-click** or drag an item across to trade one. **Enter** sells all your fish.
- Every village has its own prices, which stay the same in a world. The shop window lists what it pays per kilo. Hover over an item to compare its price with the usual one. Prices elsewhere can be much better for the fish you have.
- Each player has their own money, shown at the top of the backpack. It is saved with the world.
- Adjust the usual prices and the fish in [items.ron](content/items.ron).

### Fuel, belts and repairs

The panel in the lower right corner shows speed, fuel, drive belt and engine while you ride or stand beside a sled. It turns orange when something runs low.

- A full tank lasts the Spitfire about 12 minutes at full throttle on packed snow, the Saga 10, the Fjell 7 and the Korp 5. A gentle pace takes you much further. An empty tank stops the engine.
- The belt lasts about an hour at full throttle. A spinning track wears it much faster. Below 15 % it starts to slip and the sled loses pull. A broken belt stops the sled.
- Each village has an open workshop opposite the shop. Look for a yellow sign with a black wrench. Park inside, dismount, then use **F** (or **E** away from the saddle) to repair the nearest sled's engine and belt. It costs from 25 kr for a scratch to 200 kr for a wreck, and the hint shows the price. No fuel is included. An intact sled costs nothing.
- Park your own empty sled within 9 m and stand by the wrench sign at the workshop. Press **Y** for the snowmobile shop, **Up/Down** to choose, **Enter** to buy or switch and **Y** or **Esc** to close. The Spitfire 340 is yours from the start. The agile Saga 440 costs 5,000 kr, the deep-snow Fjell 600 costs 15,000 kr and the fast Korp 850 costs 35,000 kr. Switching back is free. Each machine keeps its own fuel, belt and damage.
- Hard crashes damage the sled. A 10 m/s impact costs 3.75% of engine health. Below 50 % it loses power, but it always limps home.
- At the red drums and workbench by the start, park within nine metres, step off and press **E** (**F** if a sled is within reach) to refuel and repair for free. This also fills the fuel cans in your backpack, as far as you can carry the weight. A can weighs 0.8 kg empty and 4.5 kg full.
- Bring spares on long trips. The supply cache has two 5 litre fuel cans, two belts and two tool kits. Step off, select one and **left-click** beside the sled. A tool kit restores half of the engine. Belts and tool kits are kept while the part is at 90 % or better. Belts and tool kits are used up. Village shops sell more. Older worlds get these spares once, as far as the cache has room.

Every player has their own sled, and its condition is saved with the world. Adjust the numbers in [upkeep.ron](config/upkeep.ron).

### Reindeer

Reindeer herds roam the land. Hit one at speed with your snowmobile and its owner comes after you on another machine two seconds later. Get 500 m away to shake them off. If you stop or step off nearby, the owner gets off to fight. Three hits knock you out for a few seconds.

### Winter Valley saves

Singleplayer uses `saves/winter-solo.ron`. The first run imports an existing `saves/winter-gear.ron` and leaves the original intact. Host Game uses a separate `saves/winter-host.ron`. The game saves the terrain seed, woodpile, supply cache, backpacks, money, owned snowmobiles and their condition after equipment changes, and wear every 30 seconds. Player and sled positions reset. New worlds use the original terrain seed.

Tracks in the snow are kept in `winter-solo.snow` and `winter-host.snow` beside those files. They are saved every 30 seconds while someone drives and when you leave the world. Everyone in a session sees the same tracks, also players who join late. Delete the `.snow` and `.snow.bak` files while the game is closed to get untouched snow back.

Older saves are upgraded when you open them. An older build cannot open an upgraded world. Return to the same host with the same Windows account on the same PC to recover your gear. The host keeps your pack while you are away. Your private guest identity lives in `%LOCALAPPDATA%\WinterValley\player.key`. Keep it private and back it up before moving computers. Losing it gives you a new identity.

A successful replacement keeps the previous save as `.ron.bak`. If recovery succeeds, the damaged file is copied to `.ron.damaged`. If **Save unavailable** appears, progress in that session will not persist. Close other copies of the game and check the save files before continuing.

Press **M** to toggle a north-up map covering 768 m. The orange arrow is you, white dots are nearby players. Follow the contours to find passes, ride over blue frozen lakes and look for spruce, pine and rare birch woods. The map stays live during play. A spruce wood lies northwest of spawn and a frozen lake to the northeast.

The world streams in 48 m sections with no course walls. Every player in a session uses the same seed. The old [winter course](content/areas/winter.ron) remains a test fixture.

You start on a snowmobile. Hold **W** to accelerate, **A/D** to steer and lean, and **S** or **Space** to brake. The mouse does not steer the machine. Move it to look around, and the view returns behind you after a second. Release the throttle to coast. Hold **R** for one second to select reverse. The two rear warning lights flash red in reverse. Release **R** and use **W** to back up. Hold **R** again for one second to select forward. On the left stick, push forward for throttle, pull back to brake and steer sideways. Press **E** on the ground to park and step off, then press **E** within two metres to ride again. The machine has real weight, suspension and a track that can spin, so it needs distance to speed up, turn and stop. It can jump, slide and roll over. Step off and on again to put it back on its track. Adjust the Spitfire in [snowmobile.ron](config/snowmobile.ron) and the others in [saga_440.ron](config/saga_440.ron), [fjell_600.ron](config/fjell_600.ron) and [korp_850.ron](config/korp_850.ron). Packed snow is blue-grey and grips best. Deep snow is white: the machine sinks, pulls away slowly and rides higher at speed, so keep moving uphill. The skis bite less there, so the rider tilts the machine into the turn and it carves. Machines press ruts into loose snow, and an old rut is much easier to drive in. A track that spins while the machine stands still digs down until the machine is stuck. Back out, or get off and on again to tramp down the snow. Ice is slippery and needs about twice the distance to stop.

On foot, hold W to move forward or S to back up. Hold A or D to walk sideways. Only the mouse turns you. The left stick uses camera-relative movement. Hold Left Alt to walk slowly, Shift to sprint or Ctrl to crouch. Press Space to jump from supported ground. Release Ctrl to stand when there is room. To change keys, see [settings](#settings). The camera follows from above and swings behind you as you turn. During play the game locks and hides the cursor while focused. Move the mouse horizontally to turn, even when standing still, or vertically to adjust camera pitch. Hold the right mouse button to use the pointer. Release it to resume aiming. Press W to move in the direction you aimed. Close the window to exit. The [meadow](content/areas/meadow.ron) and [cube scene](content/areas/test.ron) are test fixtures.

Adjust the mouse with `sensitivity` in config/camera.ron.

Press **C** to cycle from the default chase view (8 m, 20°) through overview (12 m, 35°), close (5.5 m, 12°) and first person, then back to chase. First person works on foot and while riding. Move the mouse to look around.

In an orbit view, scroll up to move closer and down to see more of the landscape. The camera zooms smoothly between 5 and 14 metres. Adjust [movement speeds](config/movement.ron) and [camera settings](config/camera.ron) and restart the game to test them.

## Workspace today

| Location | Purpose |
| --- | --- |
| [engine/](engine/) | Seven packages for shared contracts, audio, camera, input, physics, rendering and save files. |
| [sandbox/](sandbox/) | [game_app](sandbox/game_app/src/main.rs) composes the desktop plugins. The other packages implement Winter Valley player movement and world loading. |
| [shared/](shared/) | Common private-session transport and prototype lobby and replication code. |
| [games/](games/) | Independent RPG and snowmobile packages with their own scenes, camera settings and materials. |
| [config/](config/) | Window, controls, movement, camera, physics, snowmobile, upkeep and audio settings read at startup. |
| [content/areas/](content/areas/) | [Area definitions](docs/CONTENT_SYSTEM.md) for the winter, meadow and test fixtures. [items.ron](content/items.ron) beside them defines items, fish and prices. |
| [assets/](assets/) | [Materials, textures, models and shaders](docs/ASSET_PIPELINE.md) and the audio recordings. |
| [tools/](tools/) | Architecture checks, framing comparisons, asset exporters, Windows launchers and project skills. |

The [stack](docs/TECH_STACK.md) is pinned in Cargo manifests and [Cargo.lock](Cargo.lock). Run `cargo test --locked -p game_player` to exercise movement without a GPU or a physics backend. See [Development](docs/DEVELOPMENT.md#full-verification) for the full verification set.

## Debug controls

Start a game to use the debug controls. The default desktop build starts with all tools hidden. Press each key again to turn its tool off.

| Key | Tool |
| --- | --- |
| F1 | FPS, frame time, [GPU time](docs/DEVELOPMENT.md#gpu-frame-time), [opaque draws and triangles](docs/DEVELOPMENT.md#opaque-draws), [RAM and GPU memory](docs/DEVELOPMENT.md#memory-readings), entity count, player position, velocity and grounded state |
| F2 | Avian collider outlines and a two-metre reference grid |
| F3 | Mesh wireframes on supported desktop GPUs |
| F4 | Detach the camera or return to player follow |
| F5 | Command console with the [commands below](#console-commands). The hotbar is hidden while it is open. Enter submits, Backspace edits and Escape cancels. |

In free flight, use WASD, E to rise, Q to descend, Shift to boost and move the mouse to look. Build without these tools with `cargo build -p game_app --release --no-default-features`.

For a terminal report of CPU-side time by game system, run `cargo run --release --locked -p game_app --features profile-systems`. See [CPU profiling](docs/DEVELOPMENT.md#cpu-profiling) for units and limitations.

### Console commands

Type `help` in the console for a command list. While typing, movement and orbit input are captured. Close the console to use free flight while paused.

| Command | Effect |
| --- | --- |
| `inspect player`, `inspect camera`, `inspect floor`, `inspect last` | Snapshot the entity ID, position and component names. Last selects the latest debug spawn. |
| `teleport 2 -4` | Move to X and Z in metres and clear momentum. Areas with an edge keep you inside it. |
| `spawn cube`, `spawn pillar` | Drop a dynamic cube or place a static pillar three metres ahead. Both leave with the area. |
| `spawn sled spitfire`, `saga`, `fjell` or `korp` | Lend any model for a free test ride. It temporarily replaces your own machine and does not unlock the model. Use `spawn sled owned` to return to yours. |
| `sled on`, `sled off` | Switch unlimited fuel, no wear or crash damage and full engine power on, or return to the actual condition. Applies to the sleds your computer simulates until you leave the session. |
| `repair`, `refuel` | While riding, restore the belt and body of your sled or fill its tank. In multiplayer the host needs debug tools. |
| `speed 0.5` | Set simulation speed from 0.1 to 4. Use 1 for normal speed. |
| `pause`, `resume` | Freeze or resume virtual time at the selected speed. The HUD and free camera use real time. |
| `time set 15` | Set the sky to 15:00. Use a whole hour from 0 to 23. Sunrise is 6:00 and sunset is 18:00. In multiplayer any player can set the shared time, and the sky continues at normal speed during a local debug pause. |
| `weather set clear`, `weather set light snow`, `weather set blizzard`, `weather set foggy` | Start a transition to the chosen weather. Any player can request a change, and the host applies it for everyone. The automatic schedule resumes after the chosen weather runs its course. |
| `resolution 3440 1440` | Select a physical pixel size and switch to windowed mode. |
| `mode windowed`, `mode borderless`, `mode fullscreen` | Choose a decorated window, a window without borders or fullscreen at the desktop resolution. |
| `vsync on`, `vsync off` | Request synchronized or low-latency presentation, with driver fallback. |
| `fps 60`, `fps 0` | Cap the desktop loop at 15 through 500 FPS, or use 0 to remove the cap. |

Console changes last for this session. Edit [window settings](config/window.ron) to change startup defaults.

### Graphics quality

Edit the graphics block in the same file and restart the game. The prototypes use the same settings in [games/rpg/config/window.ron](games/rpg/config/window.ron) and [games/snowmobile/config/window.ron](games/snowmobile/config/window.ron), except `shader_preview`, which only Winter Valley shows. Missing values use the defaults below.

| Setting | Default | Options |
|---|---:|---|
| render_percent | 100 | 50 to 100 percent of each dimension. The HUD stays at window resolution. |
| msaa | 4 | 1 disables anti-aliasing. 4 smooths geometry edges. |
| anisotropy | 1 | 1, 2, 4, 8 or 16 for textures using the default sampler.  |
| shadow_size | 2048 | 0 disables directional shadows. Choose 512, 1024, 2048 or 4096 pixels per side. |
| ambient_occlusion | off | off, low, medium or high. Requires msaa: 1. |
| hdr | false | Enable the scene's HDR intermediate target; the display and HUD remain SDR. |
| tonemapping | tony_mc_mapface | tony_mc_mapface, linear, reinhard_luminance, aces_fitted or agx. |
| bloom_intensity | 0.0 | 0 (off) to 1; requires HDR when enabled. Start at 0.15. |
| color_saturation | 1.0 | 0 (grayscale) to 2; 1 is neutral. Non-neutral values require HDR. |
| exposure_ev100 | 9.7 | 0 to 20 EV100; one step lower doubles physical light exposure. |
| depth_of_field | off | off, gaussian or bokeh; fixed focus, not autofocus. |
| dof_focus_distance | 8.0 | 0.5 to 100 metres from the camera along its view axis. |
| dof_aperture_f_stops | 0.5 | 0.05 to 32; lower means more defocus. Blur diameter is capped at 16 scene pixels. |
| motion_blur_shutter | 0.0 | 0 (off) to 1 (one full frame of exposure); try 0.25 or 0.5. |
| motion_blur_samples | 3 | 1 to 8 samples per direction; higher costs more GPU time. |
| shader_preview | false | Show a visual-only cube using the custom WGSL shader, useful for shader development. |

For a lighter GPU workload, try 75 percent, MSAA 1 and 1024 shadows. At 3440 x 1440 this renders the scene at 2580 x 1080.

For optional contact shading, choose `ambient_occlusion: medium` and `msaa: 1`. The game falls back to no SSAO if the adapter cannot run Bevy's compute passes. For a subtle glow on bright surfaces, set `hdr: true` and `bloom_intensity: 0.15`.

Depth of field and motion blur are opt-in experiments. Fixed focus may blur the avatar when switching camera presets or zooming. Motion blur consumes per-pixel motion vectors and may reduce clarity during camera rotation; leave it off for a sharp gameplay view. Neither effect changes camera controls or the HUD.

For shader development, set `shader_preview: true` and restart. A cyan/purple checkerboard cube appears beside the spawn point, using [preview.wgsl](assets/shaders/preview.wgsl). The cube has no collider. The terminal reports the shader asset path and pipeline readiness, or the asset/compilation error. Edit the shader and restart to test changes; see [shader probes](docs/DEVELOPMENT.md#custom-wgsl-shader-probes).

Material definitions support base-color, tangent-space normal, roughness, metallic and ambient-occlusion PNG maps using Bevy's GPU PBR pipeline. A plain color tuple also works. See the [material format and texture channel conventions](docs/ASSET_PIPELINE.md#textured-materials) to author a textured surface.

For shallow surface relief, an optional [depth map](docs/ASSET_PIPELINE.md#experimental-surface-depth) enables parallax occlusion mapping. This is a visual approximation, not physical displacement; keep the texture omitted for ordinary materials and terrain.

Material definitions also support optional [emission and opacity](docs/ASSET_PIPELINE.md#emission-and-opacity), including emissive color/maps, blended transparency and alpha cutouts. These are visual properties and do not change physics.
