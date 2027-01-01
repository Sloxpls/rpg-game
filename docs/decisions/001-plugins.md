# 001 · Use Bevy plugins and shared components

The original sandbox used a single `Block` component to let physics and rendering run independently. [Decision 002](002-feature-boundaries.md) superseded that representation with separate `BoxSize`, `BodyKind` and `SurfaceMaterial` components. Independent plugin registration and headless world tests remain in use.
