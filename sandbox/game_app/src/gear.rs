//! Winter Valley equipment: what players carry, use, trade and save.
//!
//! `world` holds the shared state and each feature adds its own rules to it. `input` turns keys
//! into a request from `action`, and `session` lets the host decide it. See `docs/MODULES.md`.
pub(crate) mod action;
mod camp;
mod catch;
pub(crate) mod dealer;
pub(crate) mod fishing;
mod grid;
mod hint;
mod icons;
mod input;
pub(crate) mod inventory;
pub(crate) mod items;
pub(crate) mod places;
pub(crate) mod rumour;
mod save;
mod session;
pub(crate) mod shop;
mod slots;
mod talk;
mod trophy;
pub(crate) mod upkeep;
mod wardrobe;
pub(crate) mod world;

pub(crate) use save::{SaveFolder, WorldFile};

use bevy::prelude::*;
use game_app::actors::SessionPlayer;
use game_app::controls::Bindings;
use game_camera::CameraTarget;
use game_world::Phase;

pub struct GearPlugin;
impl Plugin for GearPlugin {
    fn build(&self, app: &mut App) {
        if !cfg!(test) {
            app.insert_resource(SaveFolder("saves".into()))
                .insert_resource(wardrobe::WardrobeFile(
                    std::path::Path::new(game_app::preferences::FOLDER).join("wardrobe.ron"),
                ));
        }
        app.init_resource::<grid::Icons>()
            .init_resource::<game_app::avatar::Outfit>()
            .init_resource::<UiScale>()
            .init_resource::<Bindings>()
            .init_resource::<upkeep::Tuning>()
            .init_resource::<upkeep::Meters>()
            .add_systems(Startup, wardrobe::restore)
            .add_systems(
                FixedUpdate,
                upkeep::measure
                    .after(game_physics::DriveVehicles)
                    .run_if(in_state(Phase::Sandbox)),
            )
            .add_systems(
                Last,
                session::close
                    .run_if(on_message::<AppExit>)
                    .run_if(in_state(Phase::Sandbox)),
            )
            .add_systems(
                OnEnter(Phase::Sandbox),
                (
                    session::begin,
                    camp::view::spawn,
                    hint::spawn,
                    dealer::view::spawn,
                    upkeep::view::spawn,
                    fishing::view::spawn,
                    trophy::spawn,
                    wardrobe::spawn,
                    grid::load,
                ),
            )
            .add_systems(
                PreUpdate,
                (talk::talk, input::input)
                    .chain()
                    .in_set(game_core::ClaimActions)
                    .after(game_core::ReadActions)
                    .run_if(in_state(Phase::Sandbox)),
            )
            .add_systems(
                Update,
                (wardrobe::select, wardrobe::draw)
                    .chain()
                    .run_if(in_state(Phase::Sandbox)),
            )
            .add_systems(
                PostUpdate,
                (
                    session::sync,
                    session::dress_replicas,
                    dealer::equip,
                    dealer::view::draw,
                    camp::view::draw,
                    hint::draw,
                    upkeep::view::draw,
                    fishing::view::holes,
                    fishing::view::rods,
                    trophy::draw,
                    grid::draw,
                    fishing::view::preview,
                )
                    .chain()
                    .run_if(in_state(Phase::Sandbox)),
            )
            .add_systems(
                OnExit(Phase::Sandbox),
                (session::close, session::end).chain(),
            );
    }
}

/// What the local player sees and points at.
#[derive(Default, Resource)]
pub(crate) struct Panel {
    ui: inventory::Controls,
    grid: grid::Grid,
    pub(crate) open: bool,
    pub(crate) wardrobe: bool,
    pub(crate) showroom: Option<usize>,
    notice: String,
    speech: Option<talk::Speech>,
}

type LocalWalker<'w, 's> =
    Query<'w, 's, (Entity, &'static Transform, Option<&'static SessionPlayer>), With<CameraTarget>>;

#[cfg(all(test, feature = "debug-tools"))]
mod probe;
