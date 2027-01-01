use bevy::prelude::*;

/// Sky, fog, sun and initial camera placement, read once at startup.
/// Insert this resource before the app starts to replace the defaults.
#[derive(Resource, Clone, Debug)]
pub struct Environment {
    /// Background color and the color that fog fades into.
    pub sky: Color,
    /// Fog distances are in metres from the camera.
    pub fog: FogFalloff,
    /// Only the rotation matters. Light travels along the local -Z axis.
    pub sun: Transform,
    /// Camera pose until a controller such as an orbit camera moves it.
    pub camera: Transform,
}

impl Default for Environment {
    fn default() -> Self {
        Self {
            sky: Color::srgb(0.55, 0.79, 0.96),
            fog: FogFalloff::Linear {
                start: 20.,
                end: 54.,
            },
            sun: Transform::from_xyz(5., 8., 3.).looking_at(Vec3::ZERO, Vec3::Y),
            camera: Transform::from_xyz(8., 7., 11.).looking_at(Vec3::Y, Vec3::Y),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Quality;
    use game_core::MainCamera;

    fn start(app: &mut App) {
        app.init_resource::<Quality>()
            .init_resource::<Environment>()
            .add_systems(Startup, crate::setup);
        app.update();
    }

    #[test]
    fn consumer_environment_reaches_the_scene() {
        let chosen = Environment {
            sky: Color::srgb(0.1, 0.2, 0.3),
            fog: FogFalloff::Linear {
                start: 3.,
                end: 400.,
            },
            sun: Transform::from_xyz(-4., 9., 1.).looking_at(Vec3::ZERO, Vec3::Y),
            camera: Transform::from_xyz(1., 2., 3.).looking_at(Vec3::ZERO, Vec3::Y),
        };
        let mut app = App::new();
        app.insert_resource(chosen.clone());
        start(&mut app);
        let world = app.world_mut();
        assert_eq!(world.resource::<ClearColor>().0, chosen.sky);
        let (fog, pose) = world
            .query_filtered::<(&DistanceFog, &Transform), With<MainCamera>>()
            .single(world)
            .unwrap();
        assert_eq!(fog.color, chosen.sky);
        assert!(matches!(
            fog.falloff,
            FogFalloff::Linear {
                start: 3.,
                end: 400.
            }
        ));
        assert_eq!(*pose, chosen.camera);
        let sun = world
            .query_filtered::<&Transform, With<DirectionalLight>>()
            .single(world)
            .unwrap();
        assert_eq!(*sun, chosen.sun);
    }
}
