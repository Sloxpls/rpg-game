//! Opt-in CPU-side timings for game systems on all Bevy worker threads.
use bevy::{
    log::{
        BoxedLayer,
        tracing::{field, span},
        tracing_subscriber::{Layer, Registry, layer::Context},
    },
    prelude::*,
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Default)]
struct Timing {
    calls: u64,
    total: Duration,
    peak: Duration,
}

#[derive(Resource, Clone, Default)]
struct Profile(Arc<Mutex<HashMap<Arc<str>, Timing>>>);

/// Time between printed reports.
#[derive(Resource)]
struct Interval(Duration);

struct Invocation {
    name: Arc<str>,
    start: Option<Instant>,
}

impl Layer<Registry> for Profile {
    fn on_new_span(&self, attrs: &span::Attributes, id: &span::Id, ctx: Context<Registry>) {
        if attrs.metadata().name() != "system" {
            return;
        }
        attrs.record(&mut |key: &field::Field, value: &dyn std::fmt::Debug| {
            if key.name() == "name" {
                let name = format!("{value:?}");
                let name = name.trim_matches('"');
                if name.starts_with("game_") {
                    ctx.span(id).unwrap().extensions_mut().insert(Invocation {
                        name: name.into(),
                        start: None,
                    });
                }
            }
        });
    }

    // Bevy reuses a span per system instance. Independent instances can overlap.
    fn on_enter(&self, id: &span::Id, ctx: Context<Registry>) {
        if let Some(run) = ctx
            .span(id)
            .unwrap()
            .extensions_mut()
            .get_mut::<Invocation>()
        {
            run.start = Some(Instant::now());
        }
    }

    fn on_exit(&self, id: &span::Id, ctx: Context<Registry>) {
        let end = Instant::now();
        if let Some(run) = ctx
            .span(id)
            .unwrap()
            .extensions_mut()
            .get_mut::<Invocation>()
            && let Some(start) = run.start.take()
        {
            let elapsed = end.duration_since(start);
            let mut rows = self.0.lock().unwrap();
            let row = rows.entry(run.name.clone()).or_default();
            row.calls += 1;
            row.total += elapsed;
            row.peak = row.peak.max(elapsed);
        }
    }
}

impl Profile {
    fn report(&self) -> String {
        use std::fmt::Write;
        let window = std::mem::take(&mut *self.0.lock().unwrap());
        let mut rows: Vec<_> = window.into_iter().collect();
        rows.sort_by_key(|(_, row)| std::cmp::Reverse(row.total));
        let mut output =
            String::from("CPU systems   total ms   mean us   peak us   calls   system");
        if rows.is_empty() {
            output.push_str("\nNo game system spans recorded. Check RUST_LOG.");
        }
        for (name, row) in rows {
            let us = row.total.as_secs_f64() * 1e6;
            writeln!(&mut output).unwrap();
            write!(
                &mut output,
                "              {:8.3}  {:8.2}  {:8.2}  {:6}   {name}",
                us / 1000.,
                us / row.calls as f64,
                row.peak.as_secs_f64() * 1e6,
                row.calls
            )
            .unwrap();
        }
        output
    }
}

fn print_report(
    time: Res<Time<Real>>,
    profile: Res<Profile>,
    every: Res<Interval>,
    mut last: Local<Duration>,
) {
    let interval = time.elapsed() - *last;
    if interval >= every.0 {
        *last = time.elapsed();
        println!(
            "Window {:.2} s\n{}",
            interval.as_secs_f64(),
            profile.report()
        );
    }
}

pub fn install(app: &mut App) -> Option<BoxedLayer> {
    let profile = Profile::default();
    app.insert_resource(profile.clone())
        .insert_resource(Interval(Duration::from_secs(2)))
        .add_systems(Last, print_report);
    Some(Box::new(profile))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::log::{tracing, tracing_subscriber::prelude::*};
    use bevy_ecs::system::RunSystemOnce;

    /// The measured drive with the time of every system. This makes the frames slower.
    #[test]
    #[ignore = "requires a desktop GPU and a release build"]
    fn drive_profile() {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
        let started = Instant::now();
        let mut app = crate::build_app(false).unwrap();
        app.insert_resource(Interval(Duration::MAX));
        crate::smoke::performance::route(&mut app, started, |world, name| {
            let sled = crate::smoke::performance::sled(world);
            println!("== {name}: sled {sled:?}");
            let report = world.resource::<Profile>().report();
            for line in report.lines().take(22) {
                println!("{line}");
            }
        });
        assert_eq!(app.run(), AppExit::Success);
    }

    #[test]
    fn collects_real_bevy_runs_and_resets_the_window() {
        fn probe() {
            std::thread::sleep(Duration::from_millis(1));
        }
        let profile = Profile::default();
        tracing::subscriber::with_default(Registry::default().with(profile.clone()), || {
            let mut world = World::new();
            for _ in 0..2 {
                world.run_system_once(probe).unwrap();
            }
            tracing::info_span!("system", name = "other::excluded").in_scope(|| {});
        });
        {
            let rows = profile.0.lock().unwrap();
            assert_eq!(rows.len(), 1);
            let row = rows.values().next().unwrap();
            assert_eq!(row.calls, 2);
            assert!(row.total >= row.peak && !row.peak.is_zero());
        }
        let report = profile.report();
        println!("{report}");
        assert!(report.contains("::probe"));
        assert!(profile.report().contains("No game system"));
    }
}
