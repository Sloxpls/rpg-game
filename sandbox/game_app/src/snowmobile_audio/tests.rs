use super::*;
use game_audio::AudioSource as MixerSource;

#[test]
fn startup_only_preloads_handles() {
    let mut app = App::new();

    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<bevy::audio::AudioSource>()
        .add_plugins((game_audio::AudioEnginePlugin, SnowmobileAudioPlugin));

    app.update();

    assert_eq!(count::<AudioPlayer>(&mut app), 0);
    assert!(app.world().contains_resource::<EngineAssets>());
}

#[test]
#[ignore = "requires local tuned recordings and a real audio output device"]
fn spitfire_audio_device_lifecycle() {
    use std::time::{Duration, Instant};

    let mut app = App::new();

    app.add_plugins((
        MinimalPlugins,
        AssetPlugin {
            file_path: format!("{}/../../assets", env!("CARGO_MANIFEST_DIR")),
            ..default()
        },
        bevy::audio::AudioPlugin::default(),
        game_audio::AudioEnginePlugin,
        SnowmobileAudioPlugin,
    ));

    let sled = mount(&mut app);

    for cycle in 0..2 {
        let deadline = Instant::now() + Duration::from_secs(12);
        let mut observed_sink = false;

        loop {
            app.update();

            match app.world().resource::<EngineState>().phase {
                EnginePhase::Starting(entity) => {
                    observed_sink |= app.world().get::<AudioSink>(entity).is_some();
                    assert_eq!(count::<MixerSource>(&mut app), 0);
                }

                EnginePhase::Running => break,
                EnginePhase::Off => panic!("mounted engine stayed off"),
            }

            assert!(
                Instant::now() < deadline,
                "startup never completed (check device and assets)"
            );

            std::thread::sleep(Duration::from_millis(10));
        }

        assert!(observed_sink);
        assert_eq!(count::<game_audio::TrackedOneShot>(&mut app), 0);

        for (throttle, seconds) in [(0.0, 1), (0.6, 2), (1.0, 5)] {
            app.world_mut()
                .get_mut::<Snowmobile>(sled)
                .unwrap()
                .throttle = throttle;

            let end = Instant::now() + Duration::from_secs(seconds);

            while Instant::now() < end {
                app.update();
                assert_eq!(count::<MixerSource>(&mut app), 0);
                assert_eq!(count::<game_audio::TrackedOneShot>(&mut app), 0);
                std::thread::sleep(Duration::from_millis(10));
            }

            assert_eq!(count::<AudioSink>(&mut app), 1);
        }

        let rider = app.world().get::<Snowmobile>(sled).unwrap().rider;

        app.world_mut().get_mut::<Snowmobile>(sled).unwrap().rider = None;

        app.update();
        assert_eq!(count::<EngineVoice>(&mut app), 0);

        if cycle == 0 {
            app.world_mut().get_mut::<Snowmobile>(sled).unwrap().rider = rider;
        }
    }
}

fn app() -> App {
    let mut app = App::new();

    app.add_plugins(MinimalPlugins)
        .init_resource::<EngineState>()
        .init_resource::<EngineAssets>()
        .init_resource::<AudioSettings>()
        .add_plugins(game_audio::AudioEnginePlugin)
        .add_systems(Update, update_engine.before(game_audio::update_mixer));

    app
}

fn mount(app: &mut App) -> Entity {
    let rider = app.world_mut().spawn(CameraTarget).id();
    app.world_mut().spawn(Snowmobile::ridden_by(rider)).id()
}

fn count<T: Component>(app: &mut App) -> usize {
    app.world_mut()
        .query_filtered::<Entity, With<T>>()
        .iter(app.world())
        .count()
}

#[test]
fn no_loops_until_backend_completion_and_no_startup_repeat() {
    let mut app = app();

    app.update();
    assert_eq!(count::<EngineVoice>(&mut app), 0);

    let sled = mount(&mut app);

    for _ in 0..100 {
        app.update();
        assert_eq!(count::<MixerSource>(&mut app), 0);
        assert_eq!(count::<game_audio::TrackedOneShot>(&mut app), 1);

        assert!(matches!(
            app.world().resource::<EngineState>().phase,
            EnginePhase::Starting(_)
        ));
    }

    let EnginePhase::Starting(start) = app.world().resource::<EngineState>().phase else {
        panic!()
    };

    app.world_mut().entity_mut(start).insert(PlaybackFinished);

    app.world_mut()
        .get_mut::<Snowmobile>(sled)
        .unwrap()
        .throttle = 1.0;

    app.update();
    assert_eq!(count::<MixerSource>(&mut app), CHANNELS.len());

    for _ in 0..20 {
        app.update();
    }

    assert_eq!(count::<MixerSource>(&mut app), CHANNELS.len());
    assert_eq!(count::<game_audio::TrackedOneShot>(&mut app), 0);

    for channel in &CHANNELS[1..] {
        assert_eq!(
            app.world()
                .resource::<AudioMixer>()
                .get(channel)
                .unwrap()
                .target_volume,
            0.0
        );
    }

    app.world_mut().get_mut::<Snowmobile>(sled).unwrap().rider = None;

    app.update();
    assert_eq!(count::<EngineVoice>(&mut app), 0);

    assert!(
        app.world()
            .resource::<AudioMixer>()
            .channels()
            .all(|(_, c)| c.volume == 0.0 && c.target_volume == 0.0)
    );
}

#[test]
fn cancelled_start_and_remount_cannot_release_stale_loops() {
    let mut app = app();
    let sled = mount(&mut app);

    app.update();

    let rider = app.world().get::<Snowmobile>(sled).unwrap().rider;

    app.world_mut().get_mut::<Snowmobile>(sled).unwrap().rider = None;

    app.update();
    assert_eq!(count::<EngineVoice>(&mut app), 0);

    app.world_mut().get_mut::<Snowmobile>(sled).unwrap().rider = rider;

    app.update();
    assert_eq!(count::<game_audio::TrackedOneShot>(&mut app), 1);
    assert_eq!(count::<MixerSource>(&mut app), 0);

    app.world_mut().despawn(sled);
    app.update();

    assert_eq!(count::<EngineVoice>(&mut app), 0);
}

#[test]
fn remote_rider_is_silent_and_medium_has_a_plateau() {
    let mut app = app();
    let remote = app.world_mut().spawn_empty().id();

    app.world_mut().spawn(Snowmobile::ridden_by(remote));
    app.update();

    assert_eq!(count::<EngineVoice>(&mut app), 0);
    assert_eq!(weights(0.5), [0.0, 1.0, 0.0]);

    for i in 0..=100 {
        let w = weights(i as f32 / 100.0);
        assert!((w.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 0.0001);
    }
}

#[test]
fn rolling_keeps_engine_in_medium_range_without_throttle() {
    let coast = smoothstep(0.8, 4.0, 8.0) * 0.42;
    assert!(coast > 0.4);

    let [idle, mid, full] = weights(coast);
    assert!(mid > idle);
    assert!(full < 0.01);
}

#[test]
fn validates_persistent_settings() {
    assert!(AudioSettings::load("../../config/audio.default.ron").is_ok());

    for value in [f32::NAN, f32::INFINITY, -0.1, 1.1] {
        assert!(
            AudioSettings {
                master: value,
                ..default()
            }
            .validate()
            .is_err()
        );
    }

    assert!(ron::from_str::<AudioSettings>("(unknown: 1.0)").is_err());
}
