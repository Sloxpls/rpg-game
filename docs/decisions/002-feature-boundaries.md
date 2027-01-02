# 002 · Feature crates and independently registered visual plugins

Accepted. Replaces decision 001, where physics and rendering shared one `Block` component. They now use `BoxSize`, `BodyKind` and `SurfaceMaterial`.

The meadow controller used to live inside world loading, input accumulated camera angles, and physics tests supplied a dummy material. Those dependencies made common changes span several responsibilities.

The executable now wires together independent feature crates. Each reads a small set of Bevy components or resources. Only the executable and renderer enable Bevy's 3D feature group. The physics crate enables Avian's 3D, parallel and parry-f32 features. It can simulate cuboids without mesh assets or a graphics device.

Keeping each visual detail in its own crate would add manifests and build targets without improving isolation. Separate grass and avatar plugins give us independent registration while sharing a rendering crate.

The cost is explicit contracts and scheduling. A change to a shared contract may require coordinated changes to its producers and consumers. Preserve those boundaries with isolated tests, a composition test and the dependency check. This is compile-time composition. No dynamic library loader or custom event framework is required.
