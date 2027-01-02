use super::{Figure, Gait, Garment, Joint, Outfit, RemoteOutfit, sled};
use crate::SledKind;
use bevy::{
    asset::LoadState,
    gltf::Gltf,
    mesh::skinning::SkinnedMesh,
    prelude::*,
    transform::helper::TransformHelper,
    world_serialization::{WorldAsset, WorldAssetRoot, WorldInstanceReady},
};
use game_camera::CameraTarget;
use game_core::{GroundContact, Locomotion, Player};
use game_player::Snowmobile;
use std::time::Duration;

pub const RIDER_MODEL: &str = "winter_valley_rider";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Clip {
    Idle,
    Walk,
    Sprint,
    CrouchDown,
    CrouchIdle,
    CrouchWalk,
    CrouchUp,
    Ride,
}

impl Clip {
    const NAMES: [&str; 8] = [
        "Stand Idle",
        "Walk",
        "Sprint",
        "Crouch Down",
        "Crouch Idle",
        "Crouch Walk",
        "Crouch Up",
        "Ride Seated",
    ];

    fn select(
        previous: Option<Self>,
        mounted: bool,
        crouched: bool,
        airborne: bool,
        speed: f32,
        finished: bool,
    ) -> Self {
        use Clip::*;
        if mounted {
            return Ride;
        }
        let was_crouched = matches!(previous, Some(CrouchDown | CrouchIdle | CrouchWalk));
        if crouched != was_crouched {
            return if crouched { CrouchDown } else { CrouchUp };
        }
        if !finished && let Some(transition @ (CrouchDown | CrouchUp)) = previous {
            return transition;
        }
        let moving = speed
            > if previous == Some(Walk) || previous == Some(CrouchWalk) {
                0.18
            } else {
                0.32
            };
        if crouched {
            return if moving { CrouchWalk } else { CrouchIdle };
        }
        if airborne || !moving {
            Idle
        } else if speed > if previous == Some(Sprint) { 4.7 } else { 5.2 } {
            Sprint
        } else {
            Walk
        }
    }

    fn cycle_rate(self, speed: f32) -> f32 {
        match self {
            Self::Walk => (speed / 3.6).clamp(0.35, 1.4),
            Self::Sprint => (speed / 7.5).clamp(0.65, 1.4),
            Self::CrouchWalk => (speed / 1.65).clamp(0.35, 1.4),
            _ => 1.,
        }
    }

    fn loops(self) -> bool {
        !matches!(self, Self::CrouchDown | Self::CrouchUp)
    }
}

#[derive(Resource)]
pub(super) struct RiderModel {
    scene: Handle<WorldAsset>,
    graph: Handle<AnimationGraph>,
    clips: [AnimationNodeIndex; 8],
}

#[derive(Default)]
pub(super) enum Loading {
    #[default]
    Start,
    Asset(Handle<Gltf>),
    Done,
}

pub(super) fn load(
    mut commands: Commands,
    mut state: Local<Loading>,
    server: Option<Res<AssetServer>>,
    models: Option<Res<Assets<Gltf>>>,
    mut graphs: Option<ResMut<Assets<AnimationGraph>>>,
) {
    let (Some(server), Some(models), Some(graphs)) = (server, models, graphs.as_deref_mut()) else {
        return;
    };
    let handle = match &*state {
        Loading::Start => {
            *state = Loading::Asset(server.load(game_rendering::model_path(RIDER_MODEL)));
            return;
        }
        Loading::Asset(handle) => handle,
        Loading::Done => return,
    };
    let Some(gltf) = models.get(handle) else {
        if matches!(server.load_state(handle.id()), LoadState::Failed(_)) {
            warn!("Could not load {RIDER_MODEL}; keeping the procedural player");
            *state = Loading::Done;
        }
        return;
    };
    if let Some((scene, graph, clips)) = model_graph(gltf) {
        commands.insert_resource(RiderModel {
            scene,
            graph: graphs.add(graph),
            clips,
        });
    } else {
        warn!("Incomplete {RIDER_MODEL} scene or clips; keeping the procedural player");
    }
    *state = Loading::Done;
}

fn model_graph(
    gltf: &Gltf,
) -> Option<(Handle<WorldAsset>, AnimationGraph, [AnimationNodeIndex; 8])> {
    let scene = gltf.scenes.first()?.clone();
    let clips: Option<Vec<_>> = Clip::NAMES
        .iter()
        .map(|&name| gltf.named_animations.get(name).cloned())
        .collect();
    let (graph, clips) = AnimationGraph::from_clips(clips?);
    Some((scene, graph, clips.try_into().ok()?))
}

#[derive(Component)]
pub(super) struct Requested;

#[derive(Component)]
struct Pending;

#[derive(Component)]
pub(super) struct Clothing {
    owner: Entity,
    garment: Garment,
}

type Wearers<'w, 's> =
    Query<'w, 's, (Has<CameraTarget>, Option<&'static RemoteOutfit>), With<Player>>;

fn worn_outfit(owner: Entity, local: Outfit, wearers: &Wearers) -> Outfit {
    match wearers.get(owner) {
        Ok((true, _)) => local,
        Ok((false, Some(outfit))) => outfit.0,
        _ => Outfit::default(),
    }
}

fn garment_visibility(garment: Garment, outfit: Outfit) -> Visibility {
    if garment.worn(outfit) {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

pub(super) fn dress(
    outfit: Res<Outfit>,
    wearers: Wearers,
    mut parts: Query<(&Clothing, &mut Visibility)>,
) {
    for (part, mut visible) in &mut parts {
        visible.set_if_neq(garment_visibility(
            part.garment,
            worn_outfit(part.owner, *outfit, &wearers),
        ));
    }
}

#[derive(Clone, Copy)]
struct Arm {
    upper: Entity,
    forearm: Entity,
    hand: Entity,
}

#[derive(Component)]
pub(super) struct Rider {
    animator: Entity,
    chest: Entity,
    arms: [Arm; 2],
    current: Option<Clip>,
    steering: f32,
}

type Unmodeled = (
    With<Player>,
    With<Gait>,
    Without<Figure>,
    Without<Requested>,
);

pub(super) fn spawn(
    mut commands: Commands,
    model: Option<Res<RiderModel>>,
    players: Query<Entity, Unmodeled>,
) {
    let Some(model) = model else { return };
    for owner in &players {
        commands.entity(owner).insert(Requested);
        commands
            .spawn((
                ChildOf(owner),
                Pending,
                WorldAssetRoot(model.scene.clone()),
                Transform::IDENTITY,
                Visibility::Hidden,
            ))
            .observe(ready);
    }
}

/// A new rider, or a shown one whose file was changed and read again.
type Loaded = Or<(With<Pending>, With<Rider>)>;

#[allow(clippy::too_many_arguments)]
fn ready(
    event: On<WorldInstanceReady>,
    mut commands: Commands,
    scenes: Query<&ChildOf, Loaded>,
    children: Query<&Children>,
    model: Res<RiderModel>,
    animators: Query<(), With<AnimationPlayer>>,
    meshes: Query<(), With<SkinnedMesh>>,
    bones: Query<(&Name, &ChildOf)>,
    fallback: Query<(), With<Joint>>,
    outfit: Res<Outfit>,
    wearers: Wearers,
) {
    let scene = event.entity;
    let Ok(parent) = scenes.get(scene) else {
        return;
    };
    let show_fallback = |commands: &mut Commands, visible| {
        for joint in children.get(parent.parent()).into_iter().flatten() {
            if fallback.contains(*joint) {
                commands.entity(*joint).insert(visible);
            }
        }
    };
    let descendants = || children.iter_descendants(scene);
    let owner = parent.parent();
    let worn = worn_outfit(owner, *outfit, &wearers);
    let mut players = descendants().filter(|entity| animators.contains(*entity));
    let animator = players.next().filter(|_| players.next().is_none());
    let find_bone = |name| {
        descendants().find(|&entity| {
            bones
                .get(entity)
                .is_ok_and(|(node, _)| node.as_str() == name)
        })
    };
    let arm = |upper_name, forearm_name, hand_name| {
        let upper = find_bone(upper_name)?;
        let forearm = find_bone(forearm_name)?;
        let hand = find_bone(hand_name)?;
        (bones.get(forearm).ok()?.1.parent() == upper
            && bones.get(hand).ok()?.1.parent() == forearm)
            .then_some(Arm {
                upper,
                forearm,
                hand,
            })
    };
    let (Some(animator), Some(chest), Some(left), Some(right), true) = (
        animator,
        find_bone("chest"),
        arm("upper_arm.L", "forearm.L", "hand.L"),
        arm("upper_arm.R", "forearm.R", "hand.R"),
        descendants().any(|entity| meshes.contains(entity)),
    ) else {
        warn!("Incomplete {RIDER_MODEL} skeletal hierarchy; keeping the procedural player");
        commands.entity(scene).despawn();
        show_fallback(&mut commands, Visibility::Inherited);
        return;
    };
    commands.entity(animator).insert((
        AnimationGraphHandle(model.graph.clone()),
        AnimationTransitions::new(),
    ));
    for node in descendants() {
        if let Ok((name, _)) = bones.get(node)
            && let Some(garment) = Garment::from_node(name.as_str())
        {
            commands.entity(node).insert((
                Clothing { owner, garment },
                garment_visibility(garment, worn),
            ));
        }
    }
    show_fallback(&mut commands, Visibility::Hidden);
    commands.entity(scene).remove::<Pending>().insert((
        Rider {
            animator,
            chest,
            arms: [left, right],
            current: None,
            steering: 0.,
        },
        Visibility::Inherited,
    ));
}

type RiderSled<'a> = (
    &'a Snowmobile,
    &'a Transform,
    Has<sled::Imported>,
    Option<&'a SledKind>,
    &'a sled::Rig,
);

pub(super) fn drive(
    model: Option<Res<RiderModel>>,
    mut riders: Query<(&ChildOf, &mut Transform, &mut Rider)>,
    mut owners: Query<(&Transform, &mut Gait, Option<&GroundContact>), Without<Rider>>,
    sleds: Query<RiderSled, Without<Rider>>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions)>,
) {
    let Some(model) = model else { return };
    for (parent, mut pose, mut rider) in &mut riders {
        let owner = parent.parent();
        let Ok((body, mut gait, contact)) = owners.get_mut(owner) else {
            continue;
        };
        let Ok((mut player, mut transitions)) = players.get_mut(rider.animator) else {
            continue;
        };
        let ridden = sleds.iter().find(|(sled, ..)| sled.rider == Some(owner));
        *pose = Transform::IDENTITY;
        rider.steering = 0.;
        if let Some((_, machine, imported, kind, rig)) = ridden {
            pose.rotation = body.rotation.inverse() * machine.rotation;
            pose.translation = body.rotation.inverse() * (machine.translation - body.translation);
            if imported && kind.copied().unwrap_or_default() == SledKind::Spitfire {
                rider.steering = rig.steering;
            } else {
                // Other sleds use the same clip, aligned with their seat position.
                let seat_offset = pose.rotation * Vec3::new(0., 0., -0.185);
                pose.translation += seat_offset;
            }
        }
        if ridden.is_some() || rider.current == Some(Clip::Ride) {
            gait.speed = 0.;
        }
        let finished = rider
            .current
            .and_then(|clip| player.animation(model.clips[clip as usize]))
            .is_none_or(|animation| animation.is_finished());
        let clip = Clip::select(
            rider.current,
            ridden.is_some(),
            contact.is_some_and(|contact| contact.crouched),
            contact.is_some_and(|contact| {
                matches!(contact.state, Locomotion::Jumping | Locomotion::Falling)
            }),
            gait.speed,
            finished,
        );
        let index = model.clips[clip as usize];
        if rider.current != Some(clip) {
            let playing = transitions.play(&mut player, index, Duration::from_millis(120));
            if clip.loops() {
                playing.repeat();
            }
            rider.current = Some(clip);
        }
        if let Some(playing) = player.animation_mut(index) {
            playing.set_speed(clip.cycle_rate(gait.speed));
        }
    }
}

pub(super) fn steer_hands(
    riders: Query<(Entity, &Rider)>,
    mut transforms: ParamSet<(TransformHelper, Query<&mut Transform>)>,
) {
    for (scene, rider) in &riders {
        if rider.steering.abs() < 0.001 {
            continue;
        }
        let (scene_pose, chest_rotation, hands) = {
            let helper = transforms.p0();
            let (Ok(scene_pose), Ok(chest)) = (
                helper.compute_global_transform(scene),
                helper.compute_global_transform(rider.chest),
            ) else {
                continue;
            };
            let hands = rider
                .arms
                .map(|arm| helper.compute_global_transform(arm.hand).ok());
            (scene_pose, chest.rotation(), hands)
        };
        // The stock Spitfire handlebar pivot in the same game-scale fitting scene as the clip.
        let pivot = scene_pose.transform_point(Vec3::new(0., 0.898, -0.243));
        let turn = Quat::from_axis_angle(scene_pose.up().into(), -rider.steering);
        // Turning the shoulders with the bar brings the far grip within reach.
        if let Ok(mut chest) = transforms.p1().get_mut(rider.chest) {
            chest.rotation *= chest_rotation.inverse() * turn * chest_rotation;
        }
        for (arm, grip) in rider.arms.into_iter().zip(hands) {
            let Some(grip) = grip else {
                continue;
            };
            let helper = transforms.p0();
            let (Ok(upper), Ok(forearm), Ok(hand)) = (
                helper.compute_global_transform(arm.upper),
                helper.compute_global_transform(arm.forearm),
                helper.compute_global_transform(arm.hand),
            ) else {
                continue;
            };
            let target = pivot + turn * (grip.translation() - pivot);
            let Some((upper_delta, forearm, hand)) =
                aim_arm(upper, forearm, hand, target, turn * grip.rotation())
            else {
                continue;
            };
            if let Ok([mut a, mut b, mut c]) =
                transforms
                    .p1()
                    .get_many_mut([arm.upper, arm.forearm, arm.hand])
            {
                a.rotation *= upper_delta;
                b.rotation = forearm;
                c.rotation = hand;
            }
        }
    }
}

fn aim_arm(
    upper: GlobalTransform,
    forearm: GlobalTransform,
    hand: GlobalTransform,
    target: Vec3,
    hand_rotation: Quat,
) -> Option<(Quat, Quat, Quat)> {
    let shoulder = upper.translation();
    let elbow = forearm.translation();
    let wrist = hand.translation();
    let a = elbow.distance(shoulder);
    let b = wrist.distance(elbow);
    if a.min(b) <= 0.001 {
        return None;
    }
    let direction = (target - shoulder).try_normalize()?;
    let distance = target
        .distance(shoulder)
        .clamp((a - b).abs() + 0.001, a + b - 0.001);
    let along = (distance * distance + a * a - b * b) / (2. * distance);
    let old_bend = elbow - shoulder;
    let bend = (old_bend - direction * old_bend.dot(direction)).try_normalize()?;
    let new_elbow = direction * along + bend * (a * a - along * along).max(0.).sqrt();
    let upper_rotation =
        Quat::from_rotation_arc(old_bend.normalize(), new_elbow.normalize()) * upper.rotation();
    let new_forearm = direction * distance - new_elbow;
    let forearm_rotation =
        Quat::from_rotation_arc((wrist - elbow).normalize(), new_forearm.normalize())
            * forearm.rotation();
    Some((
        upper.rotation().inverse() * upper_rotation,
        upper_rotation.inverse() * forearm_rotation,
        forearm_rotation.inverse() * hand_rotation,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_rider_shows_only_their_own_garment_choices() {
        let mut app = App::new();
        let local = Outfit::default();
        let remote = Garment::JACKETS[1].select(Garment::HEADWEAR[1].select(local));
        app.insert_resource(local).add_systems(Update, dress);
        let alice = app.world_mut().spawn((Player, CameraTarget)).id();
        let bob = app.world_mut().spawn((Player, RemoteOutfit(remote))).id();
        let mesh = |app: &mut App, owner, garment| {
            app.world_mut()
                .spawn((Clothing { owner, garment }, Visibility::Hidden))
                .id()
        };
        let alice_helmet = mesh(&mut app, alice, Garment::HEADWEAR[0]);
        let bob_ember = mesh(&mut app, bob, Garment::JACKETS[0]);
        let bob_fjord = mesh(&mut app, bob, Garment::JACKETS[1]);
        let bob_beanie = mesh(&mut app, bob, Garment::HEADWEAR[1]);
        app.update();
        let visible = |app: &App, entity| *app.world().get::<Visibility>(entity).unwrap();
        assert_eq!(visible(&app, alice_helmet), Visibility::Inherited);
        assert_eq!(visible(&app, bob_ember), Visibility::Hidden);
        assert_eq!(visible(&app, bob_fjord), Visibility::Inherited);
        assert_eq!(visible(&app, bob_beanie), Visibility::Inherited);
        app.world_mut()
            .entity_mut(bob)
            .insert(RemoteOutfit(Garment::JACKETS[0].select(remote)));
        app.update();
        assert_eq!(visible(&app, bob_ember), Visibility::Inherited);
        assert_eq!(visible(&app, bob_fjord), Visibility::Hidden);
        assert_eq!(visible(&app, bob_beanie), Visibility::Inherited);
    }

    #[test]
    fn classifies_walking_sprinting_and_crouch_transitions() {
        use Clip::*;
        assert_eq!(Clip::select(None, false, false, false, 4., true), Walk);
        assert_eq!(
            Clip::select(Some(Walk), false, false, false, 8., false),
            Sprint
        );
        assert_eq!(
            Clip::select(Some(Sprint), false, false, true, 8., false),
            Idle
        );
        assert_eq!(
            Clip::select(Some(Walk), false, true, false, 1., false),
            CrouchDown
        );
        assert_eq!(
            Clip::select(Some(CrouchDown), false, true, false, 0., false),
            CrouchDown
        );
        assert_eq!(
            Clip::select(Some(CrouchDown), false, true, false, 0., true),
            CrouchIdle
        );
        assert_eq!(
            Clip::select(Some(CrouchIdle), false, true, false, 1., true),
            CrouchWalk
        );
        assert_eq!(
            Clip::select(Some(CrouchWalk), false, false, false, 0., false),
            CrouchUp
        );
        assert_eq!(
            Clip::select(Some(CrouchUp), true, false, false, 6., false),
            Ride
        );
        assert_eq!(
            Clip::select(Some(Ride), false, false, false, 0., false),
            Idle
        );
    }

    #[test]
    fn turning_arms_keep_the_wrist_on_a_reachable_grip() {
        let upper = Transform::from_xyz(0.25, 1.3, 0.2);
        let elbow = Vec3::new(0.35, 1.1, 0.1);
        let wrist = Vec3::new(0.45, 1., -0.1);
        let lower = Transform::from_translation(elbow - upper.translation);
        let hand = Transform::from_translation(wrist - elbow);
        let pivot = Vec3::new(0., 0.9, -0.14);
        let turn = Quat::from_rotation_y(-0.22);
        let target = pivot + turn * (wrist - pivot);
        let (upper_delta, lower_rotation, hand_rotation) = aim_arm(
            upper.into(),
            Transform::from_translation(elbow).into(),
            Transform::from_translation(wrist).into(),
            target,
            turn,
        )
        .unwrap();
        let moved = upper
            .with_rotation(upper_delta)
            .mul_transform(lower.with_rotation(lower_rotation))
            .mul_transform(hand.with_rotation(hand_rotation));
        assert!(moved.translation.distance(target) < 0.0001);
        assert!(moved.rotation.angle_between(turn).abs() < 0.0001);
        assert!(
            aim_arm(upper.into(), upper.into(), upper.into(), target, turn).is_none(),
            "Malformed bones must leave the authored pose intact"
        );
    }
}
