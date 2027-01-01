# 004 — Physics queries and continuous collision detection

Keep Avian types inside game_physics. SceneQuery exposes solid hits in metres. The desktop connects the orbit sight line to the physics adapter so camera-only tests and rendering examples can continue to run independently. Trigger volumes have their own layer and never retract the camera.

Keep Avian 0.8.0's default swept collision detection for fast dynamic bodies against static geometry. At 60 Hz a 20 cm box moving at 300 m/s crossed a 5 cm wall with the sweep filter disabled and stayed on the near side with defaults. The regression lives in contacts.rs. This experiment covers a static wall and does not establish dynamic versus dynamic protection or a performance budget.
