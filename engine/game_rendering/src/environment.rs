use bevy::{light::light_consts, prelude::*};

/// Sky, fog, sun and initial camera placement, read once at startup.
/// Insert this resource before the app starts to replace the defaults.
#[derive(Resource, Clone, Debug)]
pub struct Environment {
    /// Background color and the color that fog fades into.
    pub sky: Color,
    /// Fog distances are in metres from the camera.
    pub fog: FogFalloff,
    /// Warms or cools the fog in the direction of the sun. `Color::NONE` disables it.
    pub fog_glow: Color,
    /// Only the rotation matters. Light travels along the local -Z axis.
    pub sun: Transform,
    pub sun_color: Color,
    /// Strength of direct sunlight in lux.
    pub sun_lux: f32,
    /// Light from the sky that fills the shadows.
    pub ambient_color: Color,
    /// Strength of the sky light in cd/m².
    pub ambient_brightness: f32,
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
            fog_glow: Color::NONE,
            sun: Transform::from_xyz(5., 8., 3.).looking_at(Vec3::ZERO, Vec3::Y),
            sun_color: Color::WHITE,
            sun_lux: light_consts::lux::AMBIENT_DAYLIGHT,
            ambient_color: Color::WHITE,
            ambient_brightness: 80.,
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
            fog_glow: Color::srgba(1., 0.5, 0.2, 0.3),
            sun_color: Color::srgb(1., 0.8, 0.6),
            sun_lux: 12_000.,
            ambient_color: Color::srgb(0.5, 0.7, 1.),
            ambient_brightness: 700.,
            camera: Transform::from_xyz(1., 2., 3.).looking_at(Vec3::ZERO, Vec3::Y),
        };
        let mut app = App::new();
        app.insert_resource(chosen.clone());
        start(&mut app);
        let world = app.world_mut();
        assert_eq!(world.resource::<ClearColor>().0, chosen.sky);
        let (fog, pose, ambient) = world
            .query_filtered::<(&DistanceFog, &Transform, &AmbientLight), With<MainCamera>>()
            .single(world)
            .unwrap();
        assert_eq!(fog.color, chosen.sky);
        assert_eq!(fog.directional_light_color, chosen.fog_glow);
        assert_eq!(ambient.color, chosen.ambient_color);
        assert_eq!(ambient.brightness, chosen.ambient_brightness);
        assert!(matches!(
            fog.falloff,
            FogFalloff::Linear {
                start: 3.,
                end: 400.
            }
        ));
        assert_eq!(*pose, chosen.camera);
        let (sun, light) = world
            .query::<(&Transform, &DirectionalLight)>()
            .single(world)
            .unwrap();
        assert_eq!(*sun, chosen.sun);
        assert_eq!(light.color, chosen.sun_color);
        assert_eq!(light.illuminance, chosen.sun_lux);
    }
}
