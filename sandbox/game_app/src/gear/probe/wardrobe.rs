use crate::gear::{
    Panel,
    wardrobe::{Choice, WardrobeFile},
};
use crate::{build_app, menu};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    ui::UiGlobalTransform,
};
use game_app::{
    avatar::{Boots, Garment, Gloves, Headwear, Jacket, Outfit, Pants},
    preferences,
};

#[test]
#[ignore = "requires a desktop GPU"]
fn wardrobe_window() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let path =
        std::path::PathBuf::from(format!("target/wardrobe-probe-{}.ron", std::process::id()));
    let first = Outfit {
        jacket: Jacket::Fjord,
        headwear: Headwear::Helmet,
        ..default()
    };
    let last = Outfit {
        jacket: Jacket::Fjord,
        headwear: Headwear::Trapper,
        pants: Pants::Moss,
        gloves: Gloves::Ochre,
        boots: Boots::Ivory,
    };
    preferences::save(&path, &first).unwrap();
    let mut app = build_app(false).unwrap();
    app.insert_resource(WardrobeFile(path.clone()));
    menu::add_pointer_test(&mut app);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1. / 60.),
    ))
    .add_systems(
        PreUpdate,
        input
            .after(bevy::input::InputSystems)
            .before(bevy::ui::UiSystems::Focus)
            .before(game_core::ReadActions),
    )
    .add_systems(Last, verify);
    assert_eq!(app.run(), AppExit::Success);
    assert_eq!(preferences::load(&path, |_| Ok(())).unwrap(), Some(last));
}

fn input(
    mut frames: Local<u32>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut window: Single<&mut Window>,
    buttons: Query<(&Choice, &UiGlobalTransform)>,
) {
    *frames += 1;
    match *frames {
        60 | 74 => keys.press(KeyCode::KeyC),
        61 | 75 => keys.release(KeyCode::KeyC),
        80 => keys.press(KeyCode::KeyE),
        81 => keys.release(KeyCode::KeyE),
        90 | 132 | 148 | 159 => keys.press(KeyCode::KeyO),
        91 | 133 | 149 | 160 => keys.release(KeyCode::KeyO),
        100 | 106 | 112 | 118 | 124 | 137 | 151 | 154 | 157 => {
            let choice = match *frames {
                100 => Some(Garment::Jacket(Jacket::Ember)),
                124 => Some(Garment::Headwear(Headwear::Trapper)),
                106 => Some(Garment::Headwear(Headwear::Beanie)),
                112 => Some(Garment::Jacket(Jacket::Fjord)),
                118 => Some(Garment::Headwear(Headwear::Helmet)),
                151 => Some(Garment::Pants(Pants::Moss)),
                154 => Some(Garment::Gloves(Gloves::Ochre)),
                157 => Some(Garment::Boots(Boots::Ivory)),
                _ => None,
            };
            let (_, transform) = buttons
                .iter()
                .find(|(button, _)| match button {
                    Choice::Close => choice.is_none(),
                    Choice::Wear(garment) => choice == Some(*garment),
                })
                .unwrap();
            window
                .bypass_change_detection()
                .set_physical_cursor_position(Some(transform.translation.as_dvec2()));
            mouse.press(MouseButton::Left);
        }
        101 | 107 | 113 | 119 | 125 | 138 | 152 | 155 | 158 => mouse.release(MouseButton::Left),
        127 => keys.press(KeyCode::Escape),
        128 => keys.release(KeyCode::Escape),
        _ => {}
    }
}

fn verify(
    mut frames: Local<u32>,
    outfit: Res<Outfit>,
    panel: Option<Res<Panel>>,
    pause: Res<menu::Pause>,
    nodes: Query<(&Name, &InheritedVisibility)>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    use Headwear::{Beanie, Helmet, Trapper};
    use Jacket::{Ember, Fjord};
    *frames += 1;
    let expected = match *frames {
        98 => (Fjord, Helmet, true),
        103 => (Ember, Helmet, true),
        109 => (Ember, Beanie, true),
        115 => (Fjord, Beanie, true),
        121 => (Fjord, Helmet, true),
        126 | 135 | 153 | 156 | 158 => (Fjord, Trapper, true),
        130 | 141 | 163 => (Fjord, Trapper, false),
        180 => {
            exit.write(AppExit::Success);
            return;
        }
        _ => return,
    };
    let moss = *frames >= 153;
    let ochre = *frames >= 156;
    let ivory = *frames >= 158;
    let panel_open = panel.is_some_and(|panel| panel.wardrobe);
    if (*outfit, panel_open, pause.open())
        != (
            Outfit {
                jacket: expected.0,
                headwear: expected.1,
                pants: if moss { Pants::Moss } else { Pants::Slate },
                gloves: if ochre {
                    Gloves::Ochre
                } else {
                    Gloves::Leather
                },
                boots: if ivory { Boots::Ivory } else { Boots::Snow },
            },
            expected.2,
            false,
        )
    {
        eprintln!(
            "Wardrobe at frame {}: expected {expected:?}, got {:?}, open {panel_open}, pause {}",
            *frames,
            *outfit,
            pause.open()
        );
        exit.write(AppExit::error());
        return;
    }
    for (name, worn) in [
        ("Wardrobe_Pants_Slate", !moss),
        ("Wardrobe_Pants_Moss", moss),
        ("Wardrobe_Gloves_Leather", !ochre),
        ("Wardrobe_Gloves_Ochre", ochre),
        ("Wardrobe_Boots_Snow", !ivory),
        ("Wardrobe_Boots_Ivory", ivory),
        ("Wardrobe_Jacket_Ember", expected.0 == Ember),
        ("Wardrobe_Jacket_Fjord", expected.0 == Fjord),
        ("Wardrobe_Headwear_Trapper", expected.1 == Trapper),
        ("Wardrobe_Headwear_Helmet", expected.1 == Helmet),
        ("Wardrobe_Headwear_Beanie", expected.1 == Beanie),
    ] {
        let visible = nodes
            .iter()
            .find(|(node, _)| node.as_str() == name)
            .map(|(_, visible)| visible.get());
        if visible != Some(worn) {
            eprintln!(
                "{name} at frame {}: expected {worn}, got {visible:?}",
                *frames
            );
            exit.write(AppExit::error());
            return;
        }
    }
    if *frames == 158 {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("target/wardrobe-window.png"));
    }
}
