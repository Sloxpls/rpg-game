# Roadmap history

Finished checkpoints and what was verified at the time. Open this only to look up an old ID or an earlier measurement. Current work is in the [roadmap](ROADMAP.md) and open ideas are in the [backlog](ROADMAP-BACKLOG.md).

## M6 presentation and shared gameplay

- [x] **M6.01** Exercise common input, rendering and positional audio in both prototypes, with one thing to pick up in each. The rules stay in the games, see [decision 030](decisions/030-shared-desktop-startup.md).

**M6.01 verification.** On Windows, headless tests cover that the rune stone and the fuel can are taken once and only from close by, that the stone is back in a new game, and that nobody in a real local session has either. In hidden windows with real sound output, both games reacted to E, their sound got louder from close by and ended with the pickup, and the text was readable. Nobody has listened to the sounds. Fuel is not used up by driving.

## Living villages

Approved by the owner on 2027-01-02. See [decision 033](decisions/033-rumours.md).

- [x] **V0.1.26** Give every lake a name, and let each village tell of one lake by its name, 400 m to 1.1 km away. Requested by the owner.

**V0.1.26 verification.** On Windows, a test in the real game heard the rumour with the lake's name and showed it on the map. Tests cover that names last and rarely repeat, and that villages in three worlds have such a lake. Nobody has searched for one by hand.

- [x] **V0.1.25** Tie the rumours of a village to one lake close by, where all fish tend to be longer and heavier while the rumour lasts. Requested by the owner.

**V0.1.25 verification.** On Windows, tests cover that villages in three worlds have such a lake, that every rumour of a village is about the same one, and that the host gives clearly heavier fish there and nowhere else. Nobody has judged by hand whether the bonus feels right.

- [x] **V0.1.24** Let one person in each village tell of a huge fish that really lives in a lake nearby, mark it on the map and keep it in the save.

**V0.1.24 verification.** On Windows, tests cover that the fish bites in about 10 % of 1,000 drops in its own lake and never elsewhere, that two players can hook it but only one lands it, that a new rumour follows, and saving and older saves. All screens fit every window with the extra line on the map. Nobody has caught one by hand, and two real computers were not tried.

- [x] **V0.1.23** Talk to villagers with F, or E away from a sled.

**V0.1.23 verification.** On Windows with an RTX 3060, a test in the real game pressed the keys: small talk, the rumour and its mark on the map. The pictures were looked at. With people, smoke and lights in view, the median frame at 3440 × 1440 stayed at 4.1 to 4.2 ms.

- [x] **V0.1.22** Let three to five people live in each village. They walk between the shop, the square and their homes by day, stop and look at a player who comes close, go home in a blizzard and sleep at night.

**V0.1.22 verification.** On Windows with an RTX 3060, pictures of a village at noon and of someone asleep were looked at. Tests cover that every route avoids houses, lamps and the workshop, that people are home at night and in storms, and that they stop for a player. Each computer moves them by itself from the shared clock. In a test, someone who arrived later found them within 3 m of where others saw them in at least 80 % of cases. Two real computers were not compared. They can be walked through.

- [x] **V0.1.21** Light windows, homes and street lamps in the evening, each home at its own time. Most go dark late at night. They follow the shared clock, so all players see the same.

**V0.1.21 verification.** On Windows with an RTX 3060, pictures from noon, 18:00, 20:00 and 02:00 were looked at. Tests cover the hours and that the clock reads the hour that was set. A second player was not tested.

- [x] **V0.1.20** Let smoke rise from every chimney and bend in a storm.

**V0.1.20 verification.** On Windows with an RTX 3060, the same pictures show it by day and night. A test covers how a puff rises, thins out and starts again unseen. In the picture of a blizzard the snow hides the smoke.

## Terrain from height maps

- [x] **6.06** Choose the material of the ground by slope and height. See [materials](TERRAIN.md#materials).

**6.06 verification.** On Windows with an RTX 3060, pictures of the `hills` test ground show rock on steep slopes only. Height is covered by a test. Flying over 1 km² took as long as before, without layers.

- [x] **6.05** Paint up to three materials over the ground with mask files. See [materials](TERRAIN.md#materials).

**6.05 verification.** On Windows with an RTX 3060, pictures of the `hills` test ground show a path from a mask. Tests cover the order of the layers and broken files. No game uses it yet.

- [x] **10.26** Remove the thin stripes on far slopes. They were no shadows: the texture of the ground was drawn once in a corner and smeared over the rest. Textures of material files now repeat and get smaller copies for the distance.

**10.26 verification.** On Windows with an RTX 3060, the stripes stayed with every shadow setting and without shadows, and went away without the texture. After the change, pictures show the whole pattern. Winter Valley makes its own snow and ice and uses none of these files.

## Terrain

- [x] **6.23** Measure the precision far from the origin. See [the physics baseline](PHYSICS_BASELINE.md#far-from-the-origin).

**6.23 verification.** On Windows, walking, resting boxes and ground heights were right up to 64 km. Drawing was not measured.

- [x] **M5.01** Complete matching terrain and collision, and test the camera on the same ridge from both directions.

**M5.01 verification.** See 6.04 and 1.12. A snowmobile was not driven over height map terrain.

- [x] **1.12** Keep the camera above slopes and ridges.

**1.12 verification.** On Windows, a walker crossed a 14 m ridge both ways with four camera settings each, also while the view circled. The camera stayed at least 0.29 m above the ground and nothing covered the walker's head.

- [x] **6.11** Draw distant terrain with less detail and without gaps.

**6.11 verification.** On Windows, a test joined patches of six different levels and found every inner edge closed. One flaw where a patch folded over itself was found and fixed. Whether the change of level is noticeable in motion was not judged.

- [x] **6.04** Build collision that matches the picture.

**6.04 verification.** On Windows, 2,000 rays hit within 2 mm of the height map, also on a map that is not square. Avian's own height field let spheres pass through the ground, so a triangle mesh is used.

- [x] **6.03** Build the ground from the heights.

**6.03 verification.** On Windows, a test compares the drawn triangles with the heights. Pictures of a 128 m and a 1 km wide map were looked at. Some far slopes showed thin stripes, solved in 10.26.

- [x] **6.02** Load a height map. See [terrain](TERRAIN.md).

**6.02 verification.** On Windows, tests load a map from its two files and name the broken one when a value or the length is wrong.

## Performance

- [x] **10.24** Measure the cost of falling snow. See [weather and smoke](PERFORMANCE.md#weather-and-smoke).

**10.24 verification.** On Windows with a Ryzen 9 7900X and RTX 3060, a blizzard cost less than 0.15 ms per frame. The measurement also found 0.85 ms for exhaust smoke at a standstill.

- [x] **15.03** Try culling of hidden objects and leave it off. See [hidden objects](PERFORMANCE.md#hidden-objects).

**15.03 verification.** On Windows with a Ryzen 9 7900X and RTX 3060, it raised the median frame from 3.2 to 5.4 ms in two runs. A dense town or a house was not tested, because the game has none.

- [x] **15.06** Measure the view distance and keep it at 4 chunks. See [view distance](PERFORMANCE.md#view-distance).

**15.06 verification.** On Windows with a Ryzen 9 7900X and RTX 3060, 3 chunks saved 0.1 ms of 3.2 ms per frame and would end before the fog. The detail of driven snow and of height map terrain was not tuned.

- [x] **15.10** Measure how the cost of finding objects grows with the world. See [finding things](PERFORMANCE.md#finding-things-in-a-large-world).

**15.10 verification.** On Windows with a Ryzen 9 7900X and RTX 3060, a ray took 134 ns among 100 objects and 209 ns among 40,000. Nothing was changed.

- [x] **15.08** Check that unused assets are freed.

**15.08 verification.** On Windows with a Ryzen 9 7900X and RTX 3060, twelve switches between the four snowmobiles left no more meshes and materials than before. Loading the whole world repeatedly is covered by 15.13.

- [x] **15.07** Measure stalls while assets load.

**15.07 verification.** On Windows with a Ryzen 9 7900X and RTX 3060, the longest frame was 6.7 ms while a snowmobile model loaded and 2.6 ms without loading. Files had been read before, so a slow disk was not measured.

- [x] **15.14** Record FPS and frame-time percentiles at 3440 × 1440. See [performance](PERFORMANCE.md#baseline).

**15.14 verification.** On Windows with a Ryzen 9 7900X and RTX 3060, a new measurement matched the recorded values: 3.2 ms (median), 4.1 ms (95 %) and 4.5 ms (99 %) while driving. For half an hour every version, old ones too, had taken twice as long, and the cause is not known.

- [x] **5.28** Measure low, medium, high and ultra presets on the same scene. See [graphics presets](PERFORMANCE.md#graphics-presets).

**5.28 verification.** On Windows with a Ryzen 9 7900X and RTX 3060 at 3440 × 1440, a frame took 2.8, 2.8, 3.2 and 3.4 ms. The pictures of Low and Ultra were compared by eye and show the same moment. The shipped look is unchanged and equals High. Weaker graphics cards were not measured.

- [x] **15.01** Record a baseline of the optimized build on a drive that is the same every time. See [performance](PERFORMANCE.md).

**15.01 verification.** On Windows with a Ryzen 9 7900X and RTX 3060, driving took 3.2 ms per frame at 3440 × 1440 (median) and 4.5 ms (99 %). Two sets of three runs differed by at most 0.02 ms in the median.

- [x] **15.12** Compare the speed before and after a change with `tools/check-performance.ps1`. See [compare a change](PERFORMANCE.md#compare-a-change).

**15.12 verification.** On Windows with a Ryzen 9 7900X and RTX 3060, an unchanged game passed, and switching culling or instancing off was reported as worse. It needs a graphics card, so CI does not run it.

- [x] **15.15** Record the most memory used on the measured drive.

**15.15 verification.** On Windows with a Ryzen 9 7900X and RTX 3060, the game used 540 MiB of RAM and 394 MiB of graphics memory at 3440 × 1440, with 768 MiB reserved. Long sessions and multiplayer were not measured.

- [x] **15.16** Measure the loading time.

**15.16 verification.** On Windows with a Ryzen 9 7900X and RTX 3060, the menu appeared after 0.7 s and the first picture of the world after 0.26 s. The whole view was there after 2.8 s. This is a release build whose files had been read before. A first start after turning on the computer was not measured.

- [x] **15.17** Check that the simulation keeps its speed under load. See [simulation under load](PERFORMANCE.md#simulation-under-load).

**15.17 verification.** On Windows with a Ryzen 9 7900X and RTX 3060, the game did 60 physics steps per second from 180 down to 5 FPS. A test without a window covers frames of 5 to 500 ms.

- [x] **15.04** Measure mesh instancing. See [culling and instancing](PERFORMANCE.md#culling-and-instancing).

**15.04 verification.** On Windows with a Ryzen 9 7900X and RTX 3060, a frame took 10.2 ms without it and 3.2 ms with it, and the main view went from 438 draw calls to 9.

- [x] **15.02** Measure frustum culling. See [culling and instancing](PERFORMANCE.md#culling-and-instancing).

**15.02 verification.** On Windows with a Ryzen 9 7900X and RTX 3060, at 3440 × 1440, culling saved 0.5 ms per frame and 57 % of the triangles on the measured drive.

- [x] **15.09** Check that resting physics objects sleep and wake. See [resting boxes](PHYSICS_BASELINE.md#resting-boxes).

**15.09 verification.** On Windows with a Ryzen 9 7900X and RTX 3060, 1,000 resting boxes cost 0.20 ms per step asleep and 1.69 ms awake. Tests cover a thrown box, a machine and removed ground. Winter Valley has hardly any loose objects yet, so it gains little today.

## Engine separation

- [x] **15.13** Open and close the world 12 times and check that nothing stays behind. See [memory after repeated loads](DEVELOPMENT.md#memory-after-repeated-loads).

**15.13 verification.** On Windows with an RTX 3060, the menu held the same 604 entities, 5 meshes, 33 images and 1 material after every load. RAM stayed between 650 and 663 MiB and graphics memory at 155 MiB. The test failed as it should when one mesh was leaked on purpose. Each load lasted 4 seconds of play, so leaks during long play or in multiplayer are not covered.

- [x] **15.11** Measure the most expensive game systems on a recorded drive and speed up what matters. Requested by the owner.

**15.11 verification.** On Windows with a Ryzen 9 7900X and RTX 3060 at 1280 × 720 without VSync, driving took 2.65 ms per frame (median) and 3.44 ms (99 %) in a release build. Reindeer animation was the most expensive game system. It went from 137 to 38 µs per frame by recognizing the joints once, and a temporary comparison over 600 frames gave exactly the same poses. The portal and `run-game.ps1` started an unoptimized build that took 24.5 ms. Their new `play` profile takes 2.9 ms. Opening the world still takes about 0.2 s in one frame. All workspace checks passed. The portal script started the RPG courtyard and removed its copy after a normal exit. The first build of each game in that profile takes three to six minutes.

- [x] **M1.22** Save audio settings through `game_storage` and remove two unused sound functions. Requested by the owner.

**M1.22 verification.** On Windows, the workspace tests, lint, architecture, headless and no-debug checks passed. A damaged volume file now falls back to the previous one and is kept under another name. A search through all packages found no unused dependency and no other unused public function.

- [x] **M1.21** Move GPU and memory readings to `game_rendering`, playback of remote machines to `game_sessions`, and the snow and slate materials, their textures and the reindeer model to `assets/shared`. Requested by the owner.

**M1.21 verification.** On Windows, the workspace tests, lint, architecture, headless and no-debug checks and the winter drive passed. A check confirmed that the moved textures exist. Winter Valley generates its own snow, so the pictures do not show them. The code moved without changes in behavior. The snowmobile models stay with Winter Valley. The reindeer was not looked at in the game after the move.

- [x] **M1.20** Start every new game from one shared desktop package, `game_desktop`, and describe how in [Start a new game](NEW_GAME.md). Requested by the owner.

**M1.20 verification.** On Windows, the workspace tests, lint, architecture, headless and no-debug checks passed. Both prototypes opened in singleplayer, kept running for 12 seconds without warnings and were closed. Nobody has played them by hand since the change.

- [x] **M1.19** Let the engine's tests use settings and assets of their own. Requested by the owner.

**M1.19 verification.** On Windows, the workspace tests, lint, architecture, headless and no-debug checks passed. The engine's tests read copies in each package's `fixtures/` folder, and the architecture check rejects game paths in `engine/` and `shared/`. Each game now tests its own window, camera and material files through `check_materials`, which also finds missing textures.

## Physics validation

- [x] **M4.02** Load a machine with cargo and unload it again. [Payload](../engine/game_physics/src/vehicle/payload.rs) changes weight, balance and turning, and removing it restores them.

**M4.02 verification.** On Windows, tests compare the springs with values worked out by hand. In Winter Valley's setup, the Spitfire reached 22.2 m/s empty and 17.1 m/s with 150 kg, also after getting off and on, and 22.2 m/s again without it. No cargo exists in the game yet.

- [x] **M3.02** Build a second machine from the same suspension and contact parts: a four-wheeler with its own size and tuning, described by one file. See [forces against formulas](PHYSICS_BASELINE.md#forces-against-formulas).

**M3.02 verification.** On Windows, its spring forces, pull and cornering match values worked out by hand, and it drives beside the tracked machine in one world. It is a test fixture. No game has it.

- [x] **M5.02** Compare firm ground, packed snow, deep snow and ice on the same route, limit sinking and check that the drawn snow follows the physics. Numbers are in the [physics baseline](PHYSICS_BASELINE.md#the-same-route-on-snow-ice-and-firm-ground).

**M5.02 verification.** On Windows, all workspace checks passed. Ice needs 16.5 m to reach 8 m/s and 13.2 m to stop, firm ground 5.3 m and 5.9 m. The machine never sinks below 47 cm, and the drawn rut matched the physical one at 1,587 points. Only tests were added.

- [x] **M3.01** Compare the sprung vehicle with a chassis that slides on its own colliders, on the same ground with the same engine. Keep the springs, see [decision 031](decisions/031-sprung-or-sliding-chassis.md).

**M3.01 verification.** On Windows, all workspace checks passed. The two drive alike on smooth ground. Over 6 cm ridges the sliding chassis jolts about 65 times harder, and it does not show a shifted load. The comparison runs as a test and no game changed.

- [x] **M2.01** Record a repeatable physics scene without a window, with fixed inputs, tolerances and the cost of a step. See the [physics baseline](PHYSICS_BASELINE.md).

**M2.01 verification.** On Windows, all workspace checks passed. 600 steps give identical end positions at 30, 60 and 144 FPS. A step takes 0.19 ms (median) and 1.0 ms (99 %) on a Ryzen 9 7900X in a release build. Other processors were not tested.

- [x] **M2.02** Test mass, force, torque, joints, spring sag and damping against their formulas. Limits are in the [physics baseline](PHYSICS_BASELINE.md).

**M2.02 verification.** On Windows, all workspace checks passed. Everything except joints stays within 1.1 % of its formula. Joints are switched off in Avian's build here and would silently do nothing. In tests, a chain holds light loads, and a 100 kg load needs 24 substeps instead of 6. No change of solver is needed for the current games.

## Object definitions

- [x] **M4.01** Describe an object once in a versioned file and place it many times. [ObjectProfile](../engine/game_core/src/object.rs) holds size, material and whether it moves. Each copy has its own position, speed and look.

**M4.01 verification.** On Windows, all workspace checks passed. Tests refuse another version, unknown fields, wrong IDs, bad sizes and unknown materials, and show that pushing, repainting and removing one of two copies leaves the other alone. No game uses profiles yet, so nothing changes for players.

## Saves

- [x] **M7.01** Test world saves from every version, repeated saving and files that are cut off.

**M7.01 verification.** On Windows, all workspace checks passed. Worlds of versions 2 to 8 keep their item numbers, owners and money, and saving again changes nothing. A save cut off at any tested length gives way to the backup, and without a backup it is refused and left as it is. Snow tracks already had such tests. Only tests were added.

## Assets

- [x] **7.15** Replace a model without touching its collision or game data.

**7.15 verification.** The same test checked that the simulation of the machine was not changed when its model was, and that the new skis follow the steering.

- [x] **7.08** Load changed models and textures while the game runs. See [changing files](ASSET_PIPELINE.md#changing-files-while-the-game-runs).

**7.08 verification.** On Windows with a Ryzen 9 7900X and RTX 3060, a test swapped the files of a snowmobile and of the snow and wrote the rider again while all were shown, and the pictures were looked at. The rider keeps its animation. A broken file left the old model in place. Exporting from Blender into the running game was not tried.

- [x] **7.05** Show a bright box in place of a model that cannot be read.

**7.05 verification.** A test without a window covers a missing model that appears later. Broken materials and textures already had a bright replacement.

- [x] **7.04** Use loaded assets again.

**7.04 verification.** Bevy already shares a model between everything that shows it. Loading one again takes 8 ms, so a cache of our own would gain nothing and was not built.

- [x] **7.03** Load models and textures in the background. See [loading and freeing](ASSET_PIPELINE.md#loading-and-freeing).

**7.03 verification.** Bevy already did this. On Windows with a Ryzen 9 7900X and RTX 3060, a switch to another snowmobile took 8 ms and no frame took longer than 7 ms.

- [x] **7.12** List where every asset comes from and under which license. See [asset sources](ASSET_SOURCES.md).

**7.12 verification.** `tools/check-assets.ps1` failed as it should for a file without a row and for a row without a file, and CI runs it. The list uses what the files, scripts and history say. Nobody was asked. Engine sounds, menu music, models and two textures are not cleared for a release yet.

- [x] **7.06** List missing files and broken materials before the window opens, for all three desktop games. See [missing and unused files](ASSET_PIPELINE.md#missing-and-unused-files).

**7.06 verification.** On Windows, all workspace checks and the winter drive passed. The game starts anyway, because broken materials have a replacement and missing models and sounds are left out.

- [x] **12.12** Name every Winter Valley sound in [sound.rs](../sandbox/game_app/src/sound.rs) and check that its file exists.

**12.12 verification.** On Windows, all workspace checks passed. Without the menu music the game named the missing file and still opened the menu. Nobody listened to the sounds after the change.

- [x] **7.14** Find asset files that nothing names with [check-assets.ps1](../tools/check-assets.ps1), which CI runs too. It deletes nothing.

**7.14 verification.** On Windows, it reported two files added for a trial and nothing else. The five older sounds in `assets/audio/processed` (20 MB) are not used by anything and are kept until the owner decides.

## Settings

- [x] **13.14** Check the colors for deuteranopia. Delivered by 13.17.

**13.14 verification.** See that step. Nobody with deuteranopia has tried the game.

- [x] **13.05** Offer the settings of the controls. Delivered by 13.06 (keys) and 13.07 (mouse speed).

**13.05 verification.** See those steps. The dead zone of a gamepad stick can only be changed in `config/controls.ron`.

- [x] **13.08** Show how much of the land is ready while a world opens. The line goes away by itself, and driving is possible from the start.

**13.08 verification.** On Windows, a test covers the line, a picture at 40 % was looked at, and all screens still fit every window. On a 60 Hz monitor it shows for a little more than a second.

- [x] **13.17** Check the important screens without red and green. Peaks on the map got a slightly different grey, because they looked like ice.

**13.17 verification.** A test compares all map colors as seen with protanopia and deuteranopia. Pictures of the ride, the map and a bite were looked at after the same conversion. Shop, pack and wardrobe were only read in the code, and nobody with color blindness has tried the game.

- [x] **13.15** Say low fuel in words, name every map color and outline the own arrow on the map. See [colors](DEVELOPMENT.md#colors).

**13.15 verification.** A test checks that each problem of the snowmobile has its own words. A bite, the chosen slot and the marked line in shops and menus already had words, a frame or a sign.

- [x] **12.06** Control the volume of effects with its own slider. The master volume now also covers the music, and older files keep their loudness.

**12.06 verification.** Tests cover the sliders and older files. The menu fits all tested window sizes.

- [x] **12.09** Fade sounds with distance, down to nothing at a chosen distance.

**12.09 verification.** Checked with and without a sound device. Nobody has judged by ear how far away a machine should be heard.

- [x] **12.02** Play sounds from a place in the world. Other players' snowmobiles use it. See [other players](SPITFIRE_AUDIO.md#other-players).

**12.02 verification.** Tests calculate what the left and the right speaker play at 3, 40 and 200 m and after turning around. Nobody has listened to it in a session with two players.

- [x] **13.03** Choose graphics, fullscreen and VSync under **Settings**. The keys have their own page now.

**13.03 verification.** On Windows with an RTX 3060, a test with a real window switched to Ultra by mouse while the program ran. The program itself started from saved preferences in fullscreen at 3440 × 1440, with Low and without VSync, and closed normally. Switching fullscreen by hand in the menu and a second monitor were not tried. Single values, such as shadows alone, can still only be changed in `config/window.ron`.

- [x] **13.07** Choose mouse speed and field of view under **Settings**.

**13.07 verification.** On Windows, tests covered both values up to the camera, and a test with a real window changed the field of view by mouse. Nobody has played with other values than the normal ones. On foot and on the snowmobile, a wider view has not been judged.

- [x] **13.10** Check that every screen fits windows of different shapes and sizes. See [screen layouts](DEVELOPMENT.md#screen-layouts).

**13.10 verification.** On Windows with an RTX 3060, 13 screens in 18 combinations of window and interface size passed, and the pictures at 1280 × 720 and the largest size were looked at. The check found that the volume sliders covered the help line of the menu in small windows. The line and the rows of the settings are narrower now. Windows below 960 × 640, the fishing hints and the lobby with guests were not checked.

- [x] **13.11** Check menus and driving displays on ultrawide screens. See [screen layouts](DEVELOPMENT.md#screen-layouts).

**13.11 verification.** On Windows with an RTX 3060, all 13 screens fit at 3440 × 1440 and 5120 × 1440, and the pictures at 5120 × 1440 were looked at. The displays stay in the corners of the window, far from the middle on such a screen. The window was hidden, so no real ultrawide monitor was used.

- [x] **14.12** Keep volumes, keys and interface size in `preferences/`, apart from the worlds in `saves/`. Volumes of older versions are still read.

**14.12 verification.** On Windows, all workspace checks passed. In a copy of the game files the program started with a damaged preference file, kept it under another name and left `saves/` alone.

- [x] **13.06** Change 11 controls under **Settings** in the main menu. A taken key swaps, and keys with a fixed use are refused. Only differences from the shipped keys are saved.

**13.06 verification.** On Windows, all workspace checks passed, and a test with a real window changed a key by mouse and keyboard. The program read a changed key from its file. Nobody drove with changed keys. Keys of the backpack, map and fishing stay fixed, and a gamepad cannot be rebound.

- [x] **13.12** Choose an interface size of 80 to 150 % under **Settings** in the main menu. Small windows limit it so that every screen fits.

**13.12 verification.** On Windows, all workspace checks passed. In a window of 1280 × 720 the settings screen and the backpack were looked at and used at the largest size that fits, 113 %. The map, the shop and the driving displays were not looked at enlarged, and no larger window was tried.

## Version 0.1

The goal was a complete loop for two players over the internet. Each drives to the same lake, drills, catches fish, brings them to a village, sells them, buys equipment and can continue later from a save. See [Game design](GAME_DESIGN.md).

- [x] **V0.1.1** Send inventories and commands over a reliable channel, separate from poses. Keep equipment working for host and guest, serve late guests and carry more than 640 bytes.
- [x] **V0.1.2** Make the snowmobile its own object instead of a part of the player. Keep the current driving, parking and remounting unchanged.
- [x] **V0.1.3** Give each player a snowmobile in multiplayer, simulated by its driver. Covers MP.10. Test simultaneous mount requests and departure while driving.
- [x] **V0.1.3a** Improve the look of Winter Valley with light, sky, snow, ice, trees and softer shapes. Requested by the owner. Keep the terrain shape and collision unchanged.
- [x] **V0.1.4** Add a lasting player identity, items with individual properties and a versioned world save that includes the seed. Keep a departing guest's belongings. Covers MP.13 and the needed parts of phase 14.
- [x] **V0.1.4a** Simulate the snowmobile as a machine with weight, suspension, side grip and a driven track. Test slopes, jumps, walls, long turns and real terrain.
- [x] **V0.1.4b** Give ice, packed snow and powder their own grip and resistance. Add a snow depth to the whole world that machines sink into.
- [x] **V0.1.4c** Leave visible tracks that pack the snow and change later driving. Allow getting stuck.
- [x] **V0.1.4d** Share changed snow between players and store it in the world save.
- [x] **V0.1.4f** Keep track spin and skids realistic, lean and carve in deep snow, and steer machines without the mouse.
- [x] **V0.1.4e** Export a Blender snowmobile and load it in Winter Valley. Animate skis, handlebars and wheels, retain procedural fallback and verify the existing simulation and multiplayer views.
- [x] **V0.1.4g** Give snowmobiles fuel, a wearing drive belt and damage, with spares to carry and a service point at the camp. Requested by the owner.
- [x] **V0.1.5** Give lakes an identity and depth, drill holes and catch one species. Make the bite and hook setting feel immediate.
- [x] **V0.1.6** Add two more species, a village and a shop with fixed prices.

- [x] **V0.1.7** Add trout, char, lake preferences, upgraded fishing gear, 20-60 second waits and the option to display or release a fish.

- [x] **V0.1.7a** Jig for a 1-40 second wait, reel in a hooked fish, handle it with the stick and choose whether to keep or drop it. Allow inventory drops, pickup and deletion.

- [x] **V0.1.19** Add automated tests for the reindeer owner's chase. The game itself is unchanged.

**V0.1.19 verification.** On Windows, the workspace tests, lint, architecture and no-debug checks passed. Seven new tests cover hits and near misses, the delay, a single owner, giving up at 500 m, stepping off and mounting again, the knockout and leaving the world. They run without physics, so how the owner drives over terrain is not tested.

- [x] **V0.1.18** Make fuel cans weigh what they hold, 0.8 kg empty and 4.5 kg full. Requested by the owner.

**V0.1.18 verification.** On Windows, the workspace tests, lint, architecture and no-debug checks passed. Tests cover pouring, refilling with a nearly full backpack, the catalog and a version 7 world with a full backpack of cans. The weight has not been checked by hand in the backpack window.

- [x] **V0.1.17** Make the workshop price follow the damage, from 25 to 200 kr. Requested by the owner.

**V0.1.17 verification.** On Windows, the workspace tests, lint, architecture and no-debug checks and the workshop window probe passed. Tests cover the price at different wear, too little money, a repeated request and an intact sled. Belt and engine count equally.

- [x] **V0.1.16** Let a worn drive belt lose pull gradually, from 15 % down to 60 % of full pull just before it breaks. Requested by the owner.

**V0.1.16 verification.** On Windows, the workspace tests, lint, architecture and no-debug checks and the winter drive passed. Tests cover the gradual loss, a broken belt and a worn belt on a damaged engine, where only the worse of the two counts. How it feels to drive has not been tried by hand.

- [x] **V0.1.15** Make fuel use follow engine power and keep rising with speed. Requested by the owner.

**V0.1.15 verification.** On Windows, the workspace tests, lint, architecture and no-debug checks and the winter drive passed. At full throttle and top speed on firm snow a tank is calculated to last 12.0, 9.6, 7.5 and 5.1 minutes for the Spitfire, Saga, Fjell and Korp, or about 17, 17, 15 and 14 km. How it feels on a long trip has not been tried by hand.

- [x] **V0.1.12** Sell the Saga 440, Fjell 600 and Korp 850 at village workshops and keep every owned sled in a personal garage with one active at a time. Each model has its own look and driving. See [decision 028](decisions/028-snowmobile-garage.md). Requested by the owner.
- [x] **V0.1.13** Lend any model for a free test ride with `spawn sled` in the F5 console, and move the console above the item bar. Requested by the owner.

**V0.1.12–13 verification.** On Windows, 238 workspace tests and the architecture, headless and feature checks passed. On firm snow the four models reach 87, 106, 124 and 162 km/h, and the Fjell pulls away fastest in deep snow. New tests cover buying, switching, separate wear, older saves, a guest who returns under a new number and a test ride that both players see. The new `showroom_probe` buys a sled with the keyboard, and seven other window probes passed. Pictures were inspected. Workspace lint and format passed after a cleanup of `wilds/pursuit.rs`. Play by hand and across two separate networks was not tested.

- [x] **V0.1.9b** Walk sideways with A/D on foot and turn only with the mouse. Snowmobile steering is unchanged. Replaces the keyboard turning of 4.16. Requested by the owner.

**V0.1.9b verification.** On Windows, 220 workspace tests, lint and the architecture, headless and feature checks passed. At 30, 60 and 144 FPS the keys never turn the walker, two keys are not faster than one and sideways follows the aim. Pictures of the side-step were inspected. The winter drive, ice fishing, guest and debug window probes passed. Play by hand and across two separate networks was not tested.

- [x] **V0.1.9a** Ask before Esc leaves the game, with Resume, a choice that fits solo, host or guest, and Quit Game. Requested by the owner.

**V0.1.9a verification.** On Windows, 218 workspace tests, lint and the architecture, headless and feature checks passed. New tests cover resuming, a held Esc, quitting and that no key, click or steering reaches the game behind the question. Every multiplayer test now leaves through it. The new `pause_window` probe clicks Resume and Main Menu. Five other window probes passed. Play across two separate networks was not tested.

- [x] **V0.1.9** Spread different villages over the wilderness, with houses to enter, a shopkeeper and local prices. Requested by the owner.

**V0.1.9 verification.** On Windows, 216 workspace tests, lint and the architecture, headless and feature checks passed. New tests cover spacing, names, level ground and free plots for villages in several worlds, a walker who enters every house of a village and is stopped by the counter, one shopkeeper per village, and prices that differ between villages but not between host and guest. In a headless game over a local connection a guest sells a fish and buys a jig at local prices. The new `village_window` probe pictures two villages by day and night, the shop, a home, the map and a blizzard seen from indoors. Eight other window probes passed. Play across two separate networks was not tested.

**V0.1.7a verification.** The 74 active game_app binary tests passed, including separate catches over a local connection, full backpacks, duplicate commands, pickup by another player and expiration. The desktop fishing probe shortens the simulated wait and exercises the strike, reeling, handoff, stick, ground drop, pickup, inventory drag, second pickup and deletion. The host tracks up to 32 drops for five minutes. Unstored catches and ground fish are session-only. Both players need the updated build. Separate networks and long-session balance remain untested.

- [x] **V0.1.8** Expand woodland and fell regions, add rare high mountains, forest scarps and a 200 m buffer around the village and spawn. See [regional terrain](decisions/023-regional-terrain.md).

**V0.1.8 verification.** All 79 active game_app binary tests and the separate winter_drive desktop probe passed. Across four seeds, 409,600 samples yielded 74.97% woodland, 22.03% fell and 3.00% high mountains after excluding lakes. The default mountain near (-1362, -5605) has a gentler northern approach than its eastern face. Riding to the summit remains untested.

**V0.1.7 verification.** All 73 active game_app binary tests passed locally, including 200 timed drops with upgraded gear, ownership checks and two players fishing at one hole. The desktop probe skipped ahead to the bite, caught a fish, held it and released it. A Windows cursor positioning warning did not prevent the inventory actions. The 1280 x 720 Vulkan capture shows the held fish. The session carries the held item serial, while saves still store the fish in the pack. Both peers need this build. Long-session balance and play across separate networks remain untested.

**V0.1.1 verification.** On Windows, 100 workspace tests and the architecture, headless and lint checks passed. New tests cover 64 KiB of state, a late guest, 600 ordered commands from two guests and an oversized command that disconnects only its sender. Both local multiplayer window probes and the winter drive passed. The forced public-relay test also passed with both processes on one computer. Two separate networks were not tested with this build. At this step multiplayer equipment lasted only for the session.

**V0.1.2 verification.** On Windows, 103 workspace tests and the architecture, headless, feature and lint checks passed. New tests cover two players mounting one machine in the same frame, choosing the nearest free machine and a rider who disappears. The winter drive covers driving, reverse, parking and remounting. Its positions stayed within 0.1 mm of the previous build and its screenshots differed no more than two runs of that build. Both local multiplayer window probes passed. Multiplayer started on foot without machines until V0.1.3.

**V0.1.3 verification.** On Windows, 111 workspace tests and the architecture, headless, feature and lint checks passed. Two complete headless games on a local connection with 80 ms of added delay in each direction cover immediate guest steering, a refused jump, stepping off while rolling, two players reaching for one machine and leaving at full speed. Other tests cover playback with uneven packets, old claims, a full world and damaged packets. Both multiplayer window probes and the winter drive passed. Packet loss and two separate networks were not tested with this build. The prototypes use new session IDs because the shared packet format changed.

**V0.1.3a verification.** On Windows, 115 workspace tests and the architecture, headless, feature and lint checks passed. Captures of the start, spruce, pine, birch, shore and lake views were inspected, and the winter drive and both multiplayer window probes passed. GPU time on an RTX 3060 at 1280 × 720 in an optimized build went from 0.8–1.3 ms to 1.1–1.4 ms. Building a wooded chunk in a development build went from about 2.5 ms to 7–9 ms, so streaming now builds one chunk per frame instead of two. Slower graphics cards were not tested.

**V0.1.4 verification.** Local Windows tests restored the original guest's auger after restarting the host and connecting a different profile in the same slot. The guest wrote no world file. Tests also cover a non-default terrain seed, individual weight and condition, version 1 migration, autosave, locking and recovery. See [decision 016](decisions/016-world-saves.md). Persistent IDs cover players and items. Other entities and player positions remain open.

**V0.1.4a verification.** On Windows, 132 workspace tests and the architecture, headless, feature and lint checks passed. Engine tests cover settling and holding on slopes, acceleration, braking, long turns at four speeds, a jump, a wall, a slope that is too steep, parking without terrain and smooth motion at 240 FPS. Eight machines crossed the streamed terrain for 20 seconds at full throttle without sinking or flying off. The slow-connection multiplayer game, the winter drive and both multiplayer window probes passed. The feel has not been judged by a person yet. Two separate networks and packet loss were not tested with this build.

**V0.1.4b verification.** On Windows, 140 workspace tests and the architecture, headless, feature and lint checks passed. On flat ground the shipped machine reaches 12.2 m/s in two seconds on packed snow, 4.0 on bare ice and 3.5 in deep snow. Top speeds are 24, 23 and 14 m/s. It stops from top speed in 47 m on packed snow and 91 m on ice. Tests also cover recovery from a slide on ice, a slope in deep snow and the spread of snow over the map. Captures of packed snow, deep snow and ice were inspected. The winter drive and both multiplayer window probes passed. The feel has not been judged by a person yet.

**V0.1.4c verification.** On Windows, 153 workspace tests and the architecture, headless, feature and lint checks passed. In a test on real terrain a machine reached 7 m/s after three seconds in fresh deep snow and 19 m/s in its own track. Tests also cover banks, lake ice, redrawing near and far tracks, digging in on a slope, backing out and a full turn in level deep snow. Captures of ruts, banks, snow clumps and the stuck hint were inspected. The winter drive and both multiplayer window probes passed. The feel has not been judged by a person yet.

**V0.1.4d verification.** On Windows, 159 workspace tests and the architecture, headless, feature and lint checks passed. Two complete headless games drive in deep snow over a real local connection and end with identical tracks. A third player who joins afterwards gets all of them, and they remain after the host restarts. Other tests cover strokes and quads in any order, impossible strokes, damaged, foreign and newer files, saving in the background and a guest that stops reading. A generated 10 km drive takes 435 kB on disk. The winter drive, fishing, inventory, sled model, debug and both multiplayer window probes passed. Two separate networks and sessions with more than three players were not tested with this build.

**V0.1.4f verification.** On Windows, 161 workspace tests and the architecture, headless, feature and lint checks passed. Simulated full-throttle turns in 0.3 and 0.9 m of loose snow went from as much as 20 m/s of track spin and skids past 90 degrees to less than 4 m/s and 12 degrees, leaning 15 to 24 degrees inwards. Fresh deep snow gives 4.2 m/s after two seconds and 13 m/s at most. Other tests cover the free view and its return. Captures of deep-snow turns were inspected. The winter drive, fishing, inventory, sled model, debug and both multiplayer window probes passed. The feel has not been judged by a person yet.

**V0.1.6 stabilization (WV-FISH-01).** Deep-water species weights now taper gradually beyond preferred depths. On Windows, all 75 active game_app binary tests passed, including 200 consecutive drops at the first deep lake and probability checks from 6 to 30 m. The desktop ice-fishing probe and game_app lint passed. Manual long-session fishing remains to be judged. No save or session format changed.

**V0.1.6 verification.** On Windows, 171 workspace tests and the architecture, headless, feature and lint checks passed. In a headless game over a real local connection a guest sells a fish, buys a jig and finds the same money after both restart, while another guest starts with none. Other tests cover species by depth, every trade and refusal, invalid prices and fish, the map marker, and a level, dry village with free access to the counter for six seeds. Captures of the village, shop window and map were inspected. All seven window probes passed. Nobody has yet played the whole loop by hand between two separate networks. See [decision 020](decisions/020-village-and-shop.md).

**V0.1.4g verification.** On Windows, 166 workspace tests and the architecture, headless, feature and lint checks passed. In a complete headless game over a real local connection a guest burns fuel, stops with an empty tank and gets the same worn machine back after both restart. Other tests cover consumption, every item, the service point, migration of older saves, invalid settings and the force of a wall impact. Captures of the gauges, warnings and service point were inspected. All seven window probes passed. The numbers have not been tuned by playing a long trip. See [decision 019](decisions/019-sled-upkeep.md).

**V0.1.4e verification.** Workspace tests, lint, independent headless builds and the no-default-features check passed. Blender 5.3.1 exported the Spitfire 340. An invalid root preserved the last good GLB. The Windows 1280 x 720 Vulkan probes on an RTX 3060 showed the imported model, a missing-file fallback, mounting and dismounting, and both local multiplayer views. The [export guide](ASSET_PIPELINE.md#blender-snowmobiles) describes the visual fit and static belt. No physics or network formats changed.

**V0.1.5 verification.** On Windows, 123 workspace tests passed. Two local games shared one drilled hole and landed separate perch. Tests cover lake identity, depth, missing gear, range, early and late strikes, duplicate commands and pack capacity. The 1280 x 720 fishing probe showed the bite and a 443 g catch. Both multiplayer window probes and the winter drive passed. Holes last for the session. Perch use the existing saved item weight to derive length. Separate networks and public relays were not tested.

## M1 workspace and consumer boundaries

- [x] **M1.01** Move the existing packages into `engine/` and `sandbox/`. Preserve source bytes, package names, 14 local edges, features, lockfile, fixtures and launch commands. Compare metadata and all acceptance checks before and after the move. No new game entry points in this batch.
- [x] **M1.02** Isolate sandbox policy in separately reviewed pieces. Start with riding. Prove walking without sled state and unchanged winter steering, braking, obstacle clearance, parking, remounting and re-entry. Keep menu state, game-specific bindings, roster policy and concrete visuals with the consumer. Verify per-mode ownership in [Architecture](ARCHITECTURE.md).
- [x] **M1.03** Prove independent composition. Launch minimal RPG and snowmobile consumers separately with their own startup and content selection. Neither may depend on the other or the sandbox. Retain the sandbox, test an invalid dependency edge and demonstrate simulation without desktop plugins. Update the checker and CI alongside new composition roots.
- [x] **M1.04** Add a temporary developer portal that selects a game and mode. Launch separate host and guest windows from the portal. Reuse private sessions for both prototypes, preserve the Winter Valley session flow, reject cross-game invites and verify host authority, guest movement and disconnects.
- [x] **M1.05** Let each app choose its sky, fog, sun and startup camera pose. Keep the current values as engine defaults. Prove an unchanged appearance in all three apps.
- [x] **M1.06** Let each app supply its session protocol ID so that a new game needs no transport change. Keep the three existing IDs byte for byte and reject invitations from another game.
- [x] **M1.07** Give the engine one package for safe save files and use it for the Winter Valley world and its pressed snow. Keep file names, formats and behavior. Add a checklist to `AGENTS.md` for where new code belongs.
- [x] **M1.08** Move window and graphics settings into the engine. Each app supplies its own `config/window.ron`. Keep the look and startup window of all three apps.
- [x] **M1.09** Shorten what an AI tool reads before a task. Put a task map in `AGENTS.md` and split the roadmap into current work, backlog and history.
- [x] **M1.10** Split the `gear` code of Winter Valley into separate fishing, upkeep, shop, camp and save modules with few links between them.
- [x] **M1.11** Split the menu into routes, lobby and looks, and the vehicle simulation into settings, ground, belt, balance and body.
- [x] **M1.12** Register shared desktop assets in all three apps. Move stone and snowpack without changing bytes. See [decision 027](decisions/027-shared-desktop-assets.md).
- [x] **M1.13** Share the sky dome mesh and chunk coordinates, origins and neighborhoods. Keep weather, draw distance and collision policy in Winter Valley.
- [x] **M1.14** Share snapshot conversion, stale sequence rejection and pose interpolation. Each game keeps its own actor filters and update order.
- [x] **M1.15** Route tasks through five focused guides. Checked all 21 guide links and both sets of skill copies. Root instructions went from 9,634 to 7,418 bytes after integrating the route guide.
- [x] **M1.16** Split terrain meshes, vegetation, clock, joint animation and inline tests by responsibility. Preserve route packing, system order and existing test filters.
- [x] **M1.17** Extend the dependency checks to eight forbidden examples and check the transport tree for Bevy.
- [x] **M1.18** Exercise the shared grid, renderer and material library in an independent scene under the RPG prototype. The scene uses the local courtyard, shared stone and shared snowpack without Winter Valley code.

**M1.12 through M1.18 verification.** The workspace, headless builds, both prototype session tests, skill sync and architecture checks passed on Windows. The desktop material reload and sky cycle probes ran at 1280 × 720 on an RTX 3060 using Vulkan. The screenshots showed the last working material during invalid input, successful recovery and a visible moon. After integrating the upstream routes and wildlife, the route and reindeer joint-name tests passed. The sky probe ran again, but the reindeer model could not be visually checked because Git LFS could not resolve github.com and the loader received a pointer. This work does not sign off manual gameplay or public relay checks.

**M1.01 verification on Windows against `f96d0b8`.** All 44 Rust files, the lockfile, configuration, content and assets matched by hash. After normalizing paths, Cargo reported the same nine packages, 14 targets, 14 local dependencies and features. Workspace, architecture, headless and feature checks passed before and after the move. Both runs passed 73 regular tests and all ten desktop probes run separately, including local host and guest windows. Both launchers worked.

All nine winter positions and parked states, 30 camera measurements and six framing images matched exactly. Live overlays and session startup varied with timing. The public-relay diagnostic stays separate under MP.04.

**M1.02 riding batch.** The sandbox player owns mounted controls and parking in its riding module. The app supplies sled clearance between capsule resize and motion resolution. A headless regression test walks across uneven ground with no sled state, even with ride input. The desktop winter probe matched all nine recorded positions, parked states and course screenshots from M1.01.

**M1.02 mounted spawn, bindings and visuals batch.** The app converts the area's mounted start into player sled state before steering in singleplayer. The app also owns the existing desktop bindings and the avatar and sled rig. Headless checks covered first-frame mounting, re-entry and co-op walking. The winter probe matched all nine recorded poses, parked states and course screenshots from the previous batch. Both local multiplayer window probes passed.

**M1.02 phase, session and action batch.** The world owns the sandbox phase. The app owns session identity, actor scope, camera selection and debug input. The sandbox player owns ride actions. The engine consumes shared movement and camera actions plus an external-motion marker. Headless walking and riding tests and both local co-op window probes passed. All nine winter samples and screenshots, six camera reference images and 30 camera measurements matched the baseline.

**M1.03 verification.** The RPG courtyard and snowmobile course each built separately and opened a 1280 × 720 window from outside the repository root. Both responded to keyboard input and exited cleanly. Their independent headless tests passed, and the dependency checker rejected four sample edges covering game-to-sandbox, cross-game and reverse dependencies. Winter Valley's nine recorded positions, parked states and screenshots matched M1.02. Both local multiplayer window probes passed.

**M1.04 verification.** On Windows, the portal opened RPG singleplayer and separate snowmobile host and join windows. It opened Winter Valley directly in singleplayer, and Escape returned to the normal menu. Direct local host-and-guest tests for both prototypes verified authority, guest movement and disconnect cleanup. A wrong-game invite was rejected. Winter Valley's host and guest desktop probes passed, and the nine winter drive samples matched M1.03. Public relays are tracked separately.

**M1.05 and M1.06 verification.** On Windows, captures of the RPG courtyard and snowmobile course, all six framing images and the first three winter captures matched the previous build. Later winter captures and positions varied between two runs of the previous build, and the new build stayed within a similar range. Workspace, architecture, headless and feature checks passed, along with both local multiplayer window probes. A client with a different protocol ID was rejected. Old and new builds were not connected to each other, and public relays remain under MP.04.

**M1.08 verification.** On Windows, captures of the RPG courtyard and snowmobile course matched the previous build in every sampled pixel, with the same titles and window sizes. A changed size and render scale took effect in the snowmobile course. Workspace, architecture, headless and feature checks passed, along with all seven Winter Valley window probes and two quality probes.

**M1.09 verification.** All 189 open and 174 finished items of the old roadmap are in exactly one of the three files. Every path in the task map and every local link and heading link in the documentation resolves. No code changed.

**M1.10 verification.** On Windows, copies of a real singleplayer and host world went through the same long list of actions before and after the split: every kind of request at every place, fishing, trade and repairs. The saved files, the guest messages and every reply to the player were identical byte for byte. Five captures of fishing and the backpack matched in every pixel. 191 workspace tests, lint, the architecture and headless checks and all seven window probes passed.

**M1.11 verification.** On Windows, the snowmobile ran the same inputs before and after the split on firm ground, ice, fresh and packed snow, four slopes, a jump and a tumble. All 2,660 recorded states matched bit for bit. Three menu captures matched in every pixel. 203 workspace tests, lint, the architecture, headless and feature checks and seven window probes passed. The multiplayer tests stay in one file because other work was changing them.

## Phase MP

- [x] **MP.12** Bring a guest back after a lost connection, with the same figure, machine and requests. See [decision 032](decisions/032-reconnect.md).

**MP.12 verification.** On one Windows computer, tests cut the connection of a real host and guest three ways: noticed by the host, unnoticed, and while a request was open. A stranger could not take the place, and a host that quit ended the session. The test of the connection layer ran 20 times in a row. The 10 seconds of silence were not waited for in a test, and no real network between two computers was unplugged.

Part of M7. Keep singleplayer offline and simulation on the local host. The prototype uses Iroh with optional relaying. Verify the [cross-network and clipboard checks](DEVELOPMENT.md#network-verification) before MP.09–10. Confirm relay terms before release.

- [x] **MP.01** Reuse 13.01 for the desktop main menu. Verify pointer and keyboard navigation, visible focus and exit.
- [x] **MP.02** Route Singleplayer into winter and back. Verified clean re-entry and cursor ownership. The initial Host and Join notices were replaced by the MP.03–08 session screens.
- [x] **MP.03** Prototype Iroh outside the frame loop. Test a host and guest in two processes, shutdown, version mismatch and connection failure.
- [x] **MP.05** Show a private lobby with host, capacity and connected players. Verify full lobby rejection and departure.
- [x] **MP.06** Assign session player IDs and authorize actions by connection. Test duplicate names and spoofed inputs.
- [x] **MP.07** Simulate guest movement on the host. Verify two independent players, inputs and cameras.
- [x] **MP.08** Replicate authoritative snapshots and interpolate remote poses. Test late join and stale updates.
- [x] **MP.10** Synchronize snowmobile steering, parking and ownership. Test simultaneous mount requests.
- [x] **MP.13** Integrate phase 14 versioned host saves. Verify reload with stable IDs and guests unable to overwrite the world.

**Verification (2027-01-01):** MP.03 and MP.05-08 passed separate-process direct QUIC transport, protocol/version and authorization rejection, eight-participant lobby capacity, unique IDs and action validation, two independent Bevy player controllers/cameras, departure and late-join snapshots, and stale-update rejection. Host and guest desktop captures and the singleplayer winter regression passed on RTX 3060/Vulkan. MP.04 remains open: invitation expiry/revocation and the direct loopback path passed, but the explicit forced public-relay diagnostic returned `Failed(NoAddress)` and the configured public relay hostnames did not resolve in the execution environment. Verify actual clipboard sharing, direct internet and relay connectivity on two separate networks before closing MP.04. No router mapping was enabled.

## Phase 0

### Modular architecture

- [x] **0.01** Build the Rust workspace with pinned Bevy and Avian versions and a tracked lockfile
- [x] **0.02** Compose independent plugins in game_app
- [x] **0.03** Share ECS data through game_core and keep Avian in game_physics
- [x] **0.04** Separate device input, player movement and camera behavior
- [x] **0.05** Keep visual assets separate from area data
- [x] **0.06** Load validated RON configuration
- [x] **0.07** Run headless tests and enforce dependency boundaries in CI
- [x] **0.08** Document module ownership and the development workflow

## Phase 1

### Camera system

- [x] **1.01** Pull the camera back to an 8 m default orbit
- [x] **1.02** Show the horizon during normal exploration
- [x] **1.03** Frame the character near the lower third
- [x] **1.04** Set vertical FOV through configuration
- [x] **1.05** Zoom smoothly with the wheel or touchpad
- [x] **1.06** Clamp zoom to configurable limits
- [x] **1.07** Smooth camera rotation and position
- [x] **1.08** Follow the player automatically and preserve a held direction
- [x] **1.09** Added right-drag orbit and configurable sensitivity. See 4.18 for current capture behavior.
- [x] **1.10** Improve reversing. Fixed a camera jump at 30 FPS and unintended steering on S to W. Verified W to S to W and rapid alternation at 30, 60 and 144 FPS. A scripted game run confirmed straight travel and camera recovery.
- [x] **1.11** Keep the camera out of walls and restore its distance smoothly after clearing a corner.
- [x] **1.13** Handle obstructions between the avatar and camera, including narrow doorways.
- [x] **1.14** Press C to cycle smoothly through default, overview and close views. Verified invalid settings, held-key behavior and heading preservation in tests. Checked the full cycle in the rendered meadow at 1280 × 720.
- [x] **1.15** Compared 3440 x 1440 with 2560 x 1440 using the [GPU framing check](DEVELOPMENT.md#camera-framing). All three presets matched within 0.1 pixel at startup, both zoom limits, during right-drag and after release.
- [x] **1.16** Add first person to the C camera cycle in Winter Valley. Tests cover standing, crouching and seated eye height, mouse pitch, avatar visibility and returning to chase. Checked the rendered meadow at 2560 x 1440 and 3440 x 1440, and seated and crouched views in Winter Valley at 1280 x 720.

## Phase 2

### Development and debugging tools

- [x] **2.01** Display FPS
- [x] **2.02** Display average frame time
- [x] **2.03** Count entities
- [x] **2.04** Display player coordinates
- [x] **2.05** Display player velocity
- [x] **2.06** Draw Avian colliders and the ground reference grid
- [x] **2.07** Detach and restore the camera without moving the player
- [x] **2.08** Toggle the overlay and allow builds without debug tools
- [x] **2.09** Profile CPU time by system. Verified [CPU-side timings](DEVELOPMENT.md#cpu-profiling) in two consecutive meadow windows and tested aggregation and reset with Bevy systems.
- [x] **2.10** Show [GPU frame time](DEVELOPMENT.md#gpu-frame-time) in F1. Verified RTX 3060 timestamps, the unsupported path and CPU fallback for grass culling. All six camera preset screenshots matched the baseline.
- [x] **2.11** Display [game RAM, GPU allocations and adapter VRAM](DEVELOPMENT.md#memory-readings) in F1. Verified the RTX 3060 readout, invalid driver output and unavailable counters.
- [x] **2.12** Report [opaque multi-draw calls and draw commands](DEVELOPMENT.md#opaque-draws) in F1. Verified 2 calls and 10 commands on the RTX 3060 and unavailable counters without indirect drawing.
- [x] **2.13** Report opaque triangle counts after culling. Verified 78,108 triangles at spawn and 58,608 after walking in the 1280 x 720 meadow.
- [x] **2.14** Display grounded state.
- [x] **2.15** Toggle mesh wireframes independently of colliders
- [x] **2.16** Inspect a selected entity and its components
- [x] **2.17** Add an in-game debug console
- [x] **2.17a** Hide the hotbar while the F5 console is open. The inventory desktop probe verifies that it disappears and returns, and the headless test covers both F5 and Escape.
- [x] **2.17b** Add F5 repair and refuel for the mounted sled. Solo and local multiplayer tests verify that each command changes only its own values and that the host rejects a request for another sled.
- [x] **2.17c** Count pending wear before every repair, keep tool kits on a nearly whole engine, and stop the reindeer owner's machine from using the player's fuel and a place in the session. Tests cover all three.
- [x] **2.18** Add a validated teleport command
- [x] **2.19** Spawn test objects by stable ID
- [x] **2.20** Adjust simulation time scale
- [x] **2.21** Pause and resume simulation while keeping debug controls responsive
- [x] **2.22** Automate reproducible screenshots and visual comparisons
- [x] **2.23** Record structured errors with module and content context
- [x] **2.24** Handle Windows executable locks. During 1.10, Cargo could not replace target/m1/debug/game_app.exe (OS error 5). Verified a rebuild and app tests with a running session copy. See [desktop checks](DEVELOPMENT.md#desktop-regression-checks).

## Phase 3

### Physics foundation

- [x] **3.01** Register Avian3D behind the physics adapter
- [x] **3.02** Support static rigid bodies
- [x] **3.03** Support dynamic rigid bodies
- [x] **3.04** Verify falling cube contact and stable rest
- [x] **3.05** Load and validate dedicated physics settings
- [x] **3.06** Verify fixed-step behavior at different rendering frame rates
- [x] **3.07** Define collision layers
- [x] **3.08** Test collision masks and ignored pairs
- [x] **3.09** Expose shape casts through the physics adapter and test camera clearance
- [x] **3.10** Expose raycasts with hit distance and entity IDs
- [x] **3.11** Detect trigger entry and exit
- [x] **3.12** Test friction and sliding
- [x] **3.13** Test restitution and bounce
- [x] **3.14** Define reusable physical surface properties
- [x] **3.15** Evaluate continuous collision detection for fast objects. [Keep default sweeps](decisions/004-physics-queries.md).
- [x] **3.16** Add a kinematic capsule controller to the test player
- [x] **3.17** Detect stable ground contact and loss of support
- [x] **3.18** Apply gravity to the controller
- [x] **3.19** Resolve wall collisions without penetration
- [x] **3.20** Slide along walls and inside corners
- [x] **3.21** Detect slope normals
- [x] **3.22** Enforce a configurable maximum slope angle
- [x] **3.23** Traverse steps below a configurable height
- [x] **3.24** Snap to descending ground without hovering
- [x] **3.25** Detect low ceilings and block upward movement
- [x] **3.26** Detect falling and landing transitions
- [x] **3.27** Support moving platforms and carry the player with them
- [x] **3.28** Regression-test tunneling through thin walls at sprint speed

## Phase 4

### Character movement

- [x] **4.01** Move with WASD relative to the view (original mapping, superseded by 4.16)
- [x] **4.02** Sprint with Shift
- [x] **4.03** Smooth acceleration
- [x] **4.04** Smooth braking
- [x] **4.05** Turn gradually through direction changes
- [x] **4.06** Route movement through the physics controller.
- [x] **4.07** Add a walk-speed selector
- [x] **4.08** Jump from supported ground
- [x] **4.09** Crouch and prevent standing under low ceilings
- [x] **4.10** Tune air control
- [x] **4.11** Blend landing into idle or locomotion
- [x] **4.12** Test movement on uneven terrain
- [x] **4.13** Support analog input with dead zones
- [x] **4.14** Load configurable keybindings
- [x] **4.15** Expose idle, walking, running, jumping, falling, landing and crouching states independently of animation
- [x] **4.16** Hold A/D to turn continuously and W/S to drive along the character heading. The original right-drag control was superseded by 4.18.
- [x] **4.17** Added stationary mouse aiming before the capture change in 4.18. Verified 180-degree turns and release at 30, 60 and 144 FPS and stationary steering in the rendered meadow.
- [x] **4.18** Lock the cursor for mouse aiming by default. Hold the right mouse button for a free pointer and release to resume. Release capture when unfocused. GPU projection checks passed. Five of six PNGs differed from baseline215 after the first turn. The baseline is unchanged.

## Phase 5

### Graphics foundation

- [x] **5.01** Load validated graphics settings
- [x] **5.02** Select resolution
- [x] **5.03** Switch between windowed, borderless and [desktop fullscreen](decisions/005-desktop-fullscreen.md) modes
- [x] **5.04** Verify ultrawide rendering and resizing
- [x] **5.05** Toggle VSync
- [x] **5.06** Limit FPS
- [x] **5.07** Scale internal rendering resolution. Verified direct native output and 75% rendering at 960 x 540 and 2580 x 1080 with a native-resolution HUD, resize recovery, three camera presets and odd/DPI-scaled extents in ECS tests.
- [x] **5.08** Configure anti-aliasing. Verified off and 4x MSAA with isolated GPU captures of grass and pillar edges.
- [x] **5.09** Configure anisotropic filtering. Verified every accepted sampler clamp and compared 1x and 16x on a mipmapped grazing-angle test strip, with the render-world descriptor checked at startup.
- [x] **5.10** Configure shadow quality. Verified disabled, 512, 1024, 2048 and 4096 directional shadow maps and inspected the changed cast shadows. See [graphics probes](DEVELOPMENT.md#graphics-quality-probes).
- [x] **5.11** Evaluate ambient occlusion. Verified off, low and high contact shading, medium in the combined scaled probe, actual SSAO compute textures, and the no-device fallback. Keep off by default; require MSAA off and supported GPU limits.
- [x] **5.12** Configure tone mapping. Compared TonyMcMapface, linear, Reinhard luminance, ACES fitted and AgX with HDR scene captures and preserved the default appearance.
- [x] **5.13** Tune bloom. Verified optional intensity 0.15 on an emissive sphere with MSAA off and 4x, and no bloom at zero.
- [x] **5.14** Test color grading. Verified neutral, grayscale and partially desaturated scene output with the HUD unaffected, including the 75% scaled composition.
- [x] **5.15** Configure exposure. Verified validated physical EV100 configuration and brighter/darker lit surfaces at one stop around the default. See [post-processing probes](DEVELOPMENT.md#scene-post-processing-probes) and [decision 007](decisions/007-scene-post-processing.md).
- [x] **5.16** Evaluate optional depth of field. Verified Gaussian and bokeh focus at different scene depths, including 4x MSAA; keep off by default because fixed focus can blur the avatar as the camera distance changes. See [lens-effect probes](DEVELOPMENT.md#optional-lens-effect-probes) and [decision 007](decisions/007-scene-post-processing.md).
- [x] **5.17** Evaluate optional motion blur. Verified object and camera motion, sharp stationary and settled frames, 4x MSAA and combined scaled post-processing with a sharp HUD. Keep off by default. See [lens-effect probes](DEVELOPMENT.md#optional-lens-effect-probes) and [decision 007](decisions/007-scene-post-processing.md).
- [x] **5.18** Load a custom WGSL shader with diagnostics. Verified an opt-in file-backed material, real GPU pipeline creation, all three camera presets, 4x MSAA and scaled rendering, missing-file and compiler-error diagnostics with the rest of the scene intact. See [shader probes](DEVELOPMENT.md#custom-wgsl-shader-probes) and [decision 008](decisions/008-custom-shader-preview.md).
- [x] **5.19** Load base colors from material definitions
- [x] **5.20** Support base color textures. Verified actual sRGB GPU uploads, UV checkerboard/tint, shared handles and missing/corrupt PNG fallback and recovery.
- [x] **5.21** Support normal maps. Verified tangent-space shading, generated UVs/tangents and linear GPU images in all three camera presets.
- [x] **5.22** Support roughness maps. Verified packed green-channel roughness and scalar factors, with localized specular highlights on smooth stripes.
- [x] **5.23** Support metallic maps. Verified packed blue-channel metallic and scalar factors, with visible reflectivity variation.
- [x] **5.24** Support ambient occlusion maps. Verified red-channel indirect-light attenuation, shared ORM texture and combined PBR at native and 75% resolution. See [material probes](DEVELOPMENT.md#pbr-texture-material-probes) and [decision 009](decisions/009-pbr-texture-materials.md).
- [x] **5.25** Evaluate height maps and displacement. Verified optional linear depth maps and bounded GPU parallax occlusion against normal-only shading, relief mapping and a displaced mesh in all three presets and 75% rendering. Verified unchanged collision and material reload. Keep parallax opt-in; defer geometry-changing terrain displacement to matching mesh and collision work in 6.02–6.04. See [surface depth probes](DEVELOPMENT.md#surface-depth-and-displacement-evaluation) and [decision 010](decisions/010-surface-depth.md).
- [x] **5.26** Support emissive materials. Verified linear HDR emission, sRGB emissive textures, visible uniform/patterned emission with and without bloom, 75% rendering, and atomic material reload with failure recovery. See [surface probes](DEVELOPMENT.md#emission-and-opacity-probes) and [decision 011](decisions/011-emission-opacity.md).
- [x] **5.27** Support opacity and cutouts. Verified scalar/texture alpha, opaque, cutoff mask and blend against contrasting backing surfaces in all camera presets at native and 75% scene scale, with shared-handle reload and unchanged colliders. See [surface probes](DEVELOPMENT.md#emission-and-opacity-probes).

## Phase 6

### Terrain and world architecture

- [x] **6.01** Load a flat meadow from an independent area definition
- [x] **6.13** Unload and re-enter the same area without duplicate players
- [x] **6.15** Load and unload chunks by distance (Winter Valley's streamed terrain)
- [x] **6.19** Place basic boxes from RON

## Phase 7

### Asset management

- [x] **7.01** Resolve material IDs centrally with missing-material diagnostics
- [x] **7.07** Reload material colors in debug builds

## Phase 8

### Character models and animation

- [x] **8.01** Animate placeholder limbs and torso from movement speed
- [x] **8.02** Load the rigged Ember GLB for Winter Valley players
- [x] **8.03** Verify skinned joints and Spitfire hand steering
- [x] **8.06** Open a local Wardrobe with O and mix jackets and headwear on the same live rig
- [x] **8.25** Show outfit changes to other players and to late joiners. Verified with a headless host and two guests on a real local connection.
- [x] **8.26** Mix pants, gloves and boots with jackets and headwear. Leave the backpack empty. Verified all 32 request combinations, older preferences, local host and guest updates, late join and reconnection on session 25. Checked the wardrobe and rider at 1280×720 on an RTX 3060 in Winter Valley and the meadow. The corrected backpack label renders cleanly and the alternate garments follow the rig.
- [x] **8.27** Add the fur trapper hat to the wardrobe. Verified collar clearance with both jackets over 365 Blender frames, all 48 outfit requests, local preferences and multiplayer updates including late join on session 26.
- [x] **8.09** Select named animations from ground contact, speed and mount state
- [x] **8.10** Crossfade locomotion and seated clips
- [x] **8.11** Author a standing idle with breathing
- [x] **8.12** Author an in-place walking loop
- [x] **8.14** Author an in-place sprinting loop
- [x] **8.20** Author crouch transitions, idle and walking

The [Blender rider](ASSET_PIPELINE.md#blender-rider) includes a seated loop fitted to the Spitfire plus a second jacket and headwear option. Ember is the starting outfit. The Wardrobe switches individual meshes and remembers the local selection through preferences. The procedural figure is the fallback when the GLB is unavailable.

The desktop probe exercised all eight clips in Winter Valley and the seven on-foot clips in the meadow. Captures at 1280 × 720 on an RTX 3060 showed the skinned rider in all three camera presets, including seated steering and dismount in Winter Valley.

## Phase 9

### Environment and vegetation

- [x] **9.01** Render repeatable procedural grass patches

## Phase 10

### Lighting and atmosphere

- [x] **10.01** Render directional sunlight
- [x] **10.02** Render dynamic shadows
- [x] **10.03** Tune ambient lighting
- [x] **10.08** Add spotlights
- [x] **10.10** Replace the flat sky color with a sky renderer
- [x] **10.13** Apply distance fog
- [x] **10.15** Position sun and moon
- [x] **10.16** Prototype a day and night cycle
- [x] **10.17** Configure time progression
- [x] **10.17a** Set the hour through the debug console and synchronize the clock to every player.
- [x] **10.19** Add light snowfall and wind-driven blizzards to Winter Valley.
- [x] **10.23** Blend and synchronize changes among clear, light snow, blizzard and foggy conditions.

**10.10 and 10.15–10.17 verification.** The Winter Valley sky follows the camera. The sun and moon cross it in 30-minute and 15-minute arcs, respectively. The existing simulation pause and speed controls also apply to the sky. Tests cover the phase boundaries, lighting continuity, pause and world re-entry. On Windows with an RTX 3060 and Vulkan at 1280 × 720, the [desktop probe](DEVELOPMENT.md#winter-valley-sky) captured the three camera presets at dawn, the sun in two positions, and the moon and stars over the lake. Each player’s clock starts at sunrise on entry. The probe samples the cycle by advancing the clock.

**10.17a verification.** On a local connection, the host set 15:00, a guest set midnight, and a late guest received the current time. Tests also cover invalid hours, malformed messages and a guest’s local pause. The desktop probe set 08:00, 17:00 and 20:00 through the console and captured the sky at each hour. See [decision 021](decisions/021-shared-sky-clock.md).

**10.03 and 10.08 verification.** Winter Valley has dimmer ambient light and moonlight at night. The mounted snowmobile uses a wide beam close to the skis and a narrower beam farther ahead. Both brighten with forward speed. The 1280 × 720 Vulkan night drive on an RTX 3060 checked the imported and procedural sleds at a stop, at 5 and 40 km/h, while parked, and in reverse. The headless test covers full beam output and replicated sled motion.

**10.19 and 10.23 verification.** Workspace tests covered clear starts, weighted scheduling, five-to-ten-minute blizzards, interrupted blends and malformed messages. A local host and guest both changed the weather, and a late guest received the current blizzard blend. The 1280 × 720 desktop probe on an RTX 3060 captured the four conditions, a transition, the return to clear, and the blizzard in all three camera presets. Verification used one machine. Particle cost remains open under 10.24. See [decision 022](decisions/022-winter-valley-weather.md).

## Phase 12

### Audio foundation

Delivered with the snowmobile audio and the menu music, see [Spitfire audio](SPITFIRE_AUDIO.md).

- [x] **12.01** Create an audio plugin and mixer
- [x] **12.03** Control master volume
- [x] **12.04** Control music volume

## Phase 13

### User interface

- [x] **13.02** Build a pause menu (delivered as the Esc question in V0.1.9a)
- [x] **13.04** Expose audio settings (master and music sliders in the main menu)
- [x] **13.01** Build a main menu (shared with MP.01)

## Phase 14

### Save and loading

- [x] **14.01** Define a versioned save format
- [x] **14.08** Test autosaving
- [x] **14.09** Keep recoverable backup saves
- [x] **14.10** Detect corrupted saves without overwriting them
- [x] **14.11** Test migration from an older format

## Phase 16

### Technical demonstration world

- [x] **16.01** Open meadow for camera and movement testing
