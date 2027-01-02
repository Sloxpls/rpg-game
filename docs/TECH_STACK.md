# Workspace toolchain

The [toolchain file](../rust-toolchain.toml) selects stable Rust with rustfmt and Clippy. Packages use edition 2024. [Cargo.toml](../Cargo.toml) uses resolver 3. Direct versions are pinned across the workspace and individual manifests. The [lockfile](../Cargo.lock) records the complete resolution.

## Resolved dependencies

| Direct dependency | Version | Current role |
| --- | --- | --- |
| [Bevy](https://docs.rs/bevy/0.20.1/bevy/) | 0.20.1 | ECS, scheduling, states and the desktop stack. Shared features are `std`, `async_executor` and `bevy_state` with defaults off. |
| [Avian3D](https://docs.rs/crate/avian3d/0.8.0) | 0.8.0 | Only [game_physics](../engine/game_physics/Cargo.toml) enables `3d`, `parry-f32` and `parallel`. Its debug feature adds Avian's debug plugin. |
| [wgpu](https://docs.rs/wgpu/30.0.2/wgpu/) | 30.0.2 | Bevy's rendering backend. [game_rendering](../engine/game_rendering/Cargo.toml) also uses it directly for optional GPU timing. |
| [Serde](https://docs.rs/serde/1.0.230/serde/) and [RON](https://docs.rs/ron/0.12.3/ron/) | 1.0.230 and 0.12.3 | Typed configuration, area and material definitions. |
| [Iroh](https://docs.rs/iroh/1.7.0/iroh/) and Tokio | 1.7.0 and 1.55.1 | [game_network](../shared/game_network/Cargo.toml) runs a private session on a worker thread. Iroh defaults are off with `tls-ring-ml-kem` enabled. See [decision 012](decisions/012-local-host.md). |
| base64, getrandom and subtle | 0.23.1, 0.4.4 and 2.6.1 | Direct invitation dependencies in `game_network`. Other transitive versions can coexist in the lockfile. |
| flate2 | 1.2.0 | [game_app](../sandbox/game_app/Cargo.toml) compresses pressed snow for saves and the network. |

## Feature boundaries

- [game_app](../sandbox/game_app/Cargo.toml) enables Bevy 3D, UI rendering, the system clipboard, keyboard, mouse, gamepad and WAV audio support. It pins `bevy_input` 0.20.1 for key serialization. The renderer enables 3D and sprite rendering. [game_audio](../engine/game_audio/Cargo.toml) enables Bevy audio with WAV files and needs no renderer.
- The app enables `debug-tools` by default. This also enables input and physics debug features and rendering's `gpu-timing`. Optional `profile-systems` enables debug tools and tracing via `bevy_ecs` 0.20.1. The desktop app still needs graphics with default features disabled.
- The independent workspace selection excludes `game_app`, `game_rendering` and the desktop games. Each game's headless selection disables its `desktop` feature. [The architecture check](../tools/check-architecture.ps1) rejects `bevy_render`, `bevy_pbr`, `bevy_winit`, `wgpu` and `winit` in the remaining normal and development dependency tree. An app test without a visible window can still link all desktop dependencies.

## Checking a change

Run from the root with the [local Cargo cache](DEVELOPMENT.md#setup) if applicable.

```sh
cargo metadata --locked --format-version 1 --no-deps
cargo tree --locked --workspace --depth 1
cargo tree --locked -p game_physics
cargo tree --locked -p game_network
cargo tree --locked -d
```

Check the actual target and features before treating a lockfile entry as active. Consult examples matching the resolved versions. Review Bevy, its subcrates, Avian and wgpu together for compatibility on upgrade. Run the [verification suite](DEVELOPMENT.md#full-verification) and applicable desktop probes.
