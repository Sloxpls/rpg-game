# Toolchain

Stable Rust, edition 2024, Cargo resolver 3. Direct pins match the root manifest.

- [Bevy 0.20.1](https://docs.rs/bevy/0.20.1/bevy/) provides ECS, windowing and rendering.
- [Avian3D 0.8.0](https://docs.rs/crate/avian3d/0.8.0) declares Bevy ^0.20.
- [Serde 1.0.230](https://docs.rs/serde/1.0.230/serde/) derives typed decoding.
- [RON 0.12.3](https://docs.rs/ron/0.12.3/ron/) reads configuration and content.

Upgrade Bevy and Avian together after checking compatibility. Inspect cargo tree -d for duplicate engine versions and run the entire suite before accepting an upgrade.
