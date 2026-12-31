# Modules

| Crate | Public entry | Responsibility |
| --- | --- | --- |
| game_app | main | Window configuration, startup errors, plugin composition |
| game_core | Phase, Block, valid_id, read_ron | Shared state, component and decoding helpers |
| game_world | Area::load, WorldPlugin | Validate area data, spawn and clean up entities |
| game_rendering | PresentationPlugin | Camera, lighting, mesh and material resolution |
| game_physics | SimulationPlugin | Avian registration and collider setup |

Only game_app composes feature crates. Each feature depends on game_core. Core has no local dependencies.
