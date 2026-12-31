# RPG technical sandbox

Run from the workspace root with stable Rust and the native build tools described in [Development](docs/DEVELOPMENT.md).

```sh
cargo run -p game_app
```

Expected scene: a gold cube drops onto a blue slab beside a stationary pillar. The camera is fixed. Edit assets/materials/sample.ron while running a debug build to test live updates. Close the window to exit.

[Architecture](docs/ARCHITECTURE.md) · [Modules](docs/MODULES.md) · [Content](docs/CONTENT_SYSTEM.md) · [Assets](docs/ASSET_PIPELINE.md) · [Stack](docs/TECH_STACK.md) · [Roadmap](docs/ROADMAP.md)

Cargo.lock pins the dependency graph. Game design is undecided.
