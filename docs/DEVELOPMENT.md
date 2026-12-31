# Development

On Windows install Visual Studio Build Tools with Desktop development with C++ and Windows SDK, then Rust via rustup using the MSVC host. On Ubuntu install build-essential, pkg-config, libasound2-dev, libudev-dev, libx11-dev, libxi-dev, libxkbcommon-dev, libwayland-dev and libvulkan1. Use a graphics driver with Vulkan or DX12 support for the window.

From the project root run `cargo fetch --locked` and `cargo tree -d`. Keep Cargo.lock tracked. Run cargo fmt --all before verification.

If dependencies were fetched into target/cargo-home on Windows, set `$env:CARGO_HOME="$PWD\target\cargo-home"` in each new PowerShell session before running Cargo. Cleaning target also removes this local cache.

Run `cargo test -p game_physics --test drop` to simulate three seconds without opening a window. The test checks that the cube falls and remains within 0.05 units of its expected resting height during the final half second.

```sh
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Cargo runs tests from each package directory. The headless integration test uses MinimalPlugins and StatesPlugin. For the graphics and collision smoke test follow README.md. Check that the cube comes to rest, changing the sample color affects both gold objects, and closing the window ends the process.
