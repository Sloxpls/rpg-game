use super::*;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhysicsSettings {
    fixed_hz: u16,
    gravity: f32,
    #[serde(default)]
    controller: controller::Limits,
}

impl PhysicsSettings {
    pub fn load(path: &str) -> Result<Self, String> {
        let settings: Self = game_core::read_ron(path)?;
        if !settings.controller.valid()
            || !(15..=240).contains(&settings.fixed_hz)
            || !(0.0..=100.0).contains(&settings.gravity)
        {
            return Err(format!(
                "{path}: expected slope_degrees in 1..=85, step_height and snap in 0..=0.5, fixed_hz in 15..=240 and gravity in 0..=100 m/s²"
            ));
        }
        Ok(settings)
    }
}

impl Plugin for PhysicsSettings {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.controller)
            .insert_resource(Time::<Fixed>::from_hz(self.fixed_hz.into()))
            .insert_resource(Gravity(Vec3::NEG_Y * self.gravity));
    }
}

#[test]
fn rejects_malformed_and_unsafe_settings() {
    let path = std::env::temp_dir().join(format!("physics-{}.ron", std::process::id()));
    let file = path.to_str().unwrap();
    for data in [
        "(",
        "(fixed_hz:60,gravity:9.81,controller:(slope_degrees:92.,step_height:0.2,snap:0.1))",
        "(fixed_hz:0,gravity:9.81)",
        "(fixed_hz:60,gravity:NaN)",
        "(fixed_hz:60,gravity:-1.)",
        "(fixed_hz:60,gravity:9.81,extra:1)",
    ] {
        std::fs::write(&path, data).unwrap();
        assert!(PhysicsSettings::load(file).err().unwrap().contains(file));
    }
    std::fs::remove_file(path).unwrap();
}
