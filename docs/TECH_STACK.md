# Toolchain

Stable Rust, edition 2024, Cargo resolver 3. Direct pins match the root manifest.

- [Bevy 0.20.1](https://docs.rs/bevy/0.20.1/bevy/) provides ECS, windowing and rendering.
- [wgpu 30.0.2](https://docs.rs/wgpu/30.0.2/wgpu/) supplies timestamp query types for game_rendering's optional GPU timer. Keep this pin aligned with bevy_render.
- [Avian3D 0.8.0](https://docs.rs/crate/avian3d/0.8.0) declares Bevy ^0.20.
- [Serde 1.0.230](https://docs.rs/serde/1.0.230/serde/) derives typed decoding.
- [RON 0.12.3](https://docs.rs/ron/0.12.3/ron/) reads configuration and content.
- [Iroh 1.7.0](https://docs.rs/iroh/1.7.0/iroh/) supplies encrypted peer connectivity, with Tokio 1.55.1 on a separate network worker. Only the ring TLS feature (including ML-KEM) is enabled; UPnP/NAT-PMP port mapping and address publishing are omitted.
- Bevy's system_clipboard feature supplies invitation copy/paste in game_app. game_network uses Base64 0.23.1, getrandom 0.4.4 and subtle 2.6.1 for bounded invitation encoding, OS randomness and constant-time token comparison.

The shared Bevy dependency enables std, async_executor and bevy_state. Each feature opts into extra capabilities where needed. The desktop app and rendering crate enable Bevy's 3D group. Audio and UI rendering can be enabled when their features are introduced. Avian uses cuboids without mesh imports or the debug renderer.

Upgrade Bevy and Avian together after checking compatibility. Inspect cargo tree -d for duplicate engine versions and run the entire suite before accepting an upgrade.
