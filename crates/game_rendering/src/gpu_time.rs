//! Measure a render graph with two hardware timestamps. The HUD never waits for the GPU.
use bevy::{
    prelude::*,
    render::{
        RenderApp, RenderStartup,
        renderer::{
            PendingCommandBuffers, RenderDevice, RenderGraph, RenderGraphSystems, RenderQueue,
        },
    },
};
use std::sync::{Arc, Mutex};
use wgpu::{
    Buffer, BufferDescriptor, BufferUsages, Features, MapMode, QuerySet, QuerySetDescriptor,
    QueryType,
};

mod draws;
pub use draws::DrawCounts;

pub struct GpuTimerPlugin;

impl Plugin for GpuTimerPlugin {
    fn build(&self, app: &mut App) {
        let timer = GpuTimer::default();
        app.insert_resource(timer.clone());
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(timer)
                .add_systems(RenderStartup, setup)
                .add_systems(
                    RenderGraph,
                    (
                        begin.in_set(RenderGraphSystems::Begin),
                        draws::capture.after(end).before(RenderGraphSystems::Submit),
                        end.after(RenderGraphSystems::Render)
                            .before(RenderGraphSystems::Submit),
                    ),
                );
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum GpuFrameTime {
    Unsupported,
    Waiting,
    Unavailable,
    Measured(f64),
}

#[derive(Default)]
struct Samples {
    total_ms: f64,
    count: u32,
    failed: bool,
}

#[derive(Default)]
struct State {
    supported: bool,
    enabled: bool,
    session: u64,
    in_flight: Option<u64>,
    samples: Samples,
    draws: draws::Readback,
}

/// Shared by the main world, render world and asynchronous readback callback.
#[derive(Resource, Clone, Default)]
pub struct GpuTimer(Arc<Mutex<State>>);

impl GpuTimer {
    pub fn set_enabled(&self, enabled: bool) {
        let mut state = self.0.lock().unwrap();
        if enabled != state.enabled {
            state.enabled = enabled;
            state.session += 1;
            state.samples = Samples::default();
            state.draws = default();
        }
    }

    /// Mean of completed GPU samples since the last call, in milliseconds.
    pub fn take_window(&self) -> GpuFrameTime {
        let mut state = self.0.lock().unwrap();
        let samples = std::mem::take(&mut state.samples);
        if !state.supported {
            GpuFrameTime::Unsupported
        } else if samples.count > 0 {
            GpuFrameTime::Measured(samples.total_ms / f64::from(samples.count))
        } else if samples.failed {
            GpuFrameTime::Unavailable
        } else {
            GpuFrameTime::Waiting
        }
    }

    fn start(&self) -> Option<u64> {
        let mut state = self.0.lock().unwrap();
        // Keep one readback in flight. Never reuse a mapped buffer or wait for it.
        if !state.supported || !state.enabled || state.in_flight.is_some() {
            return None;
        }
        state.in_flight = Some(state.session);
        state.in_flight
    }

    fn complete(&self, session: u64, ms: Option<f64>) {
        let mut state = self.0.lock().unwrap();
        // A callback from a lost device must not release its replacement's buffer.
        if state.in_flight != Some(session) {
            return;
        }
        state.in_flight = None;
        if session != state.session {
            return;
        }
        if let Some(ms) = ms {
            state.samples.count += 1;
            state.samples.total_ms += ms;
        } else {
            state.samples.failed = true;
        }
    }
}

#[derive(Resource)]
struct Queries {
    set: QuerySet,
    resolve: Buffer,
    readback: Buffer,
    period_ns: f64,
    recording: Option<u64>,
}

const BYTES: u64 = 16;

fn supported(features: Features, period: f64) -> bool {
    features.contains(Features::TIMESTAMP_QUERY | Features::TIMESTAMP_QUERY_INSIDE_ENCODERS)
        && period.is_finite()
        && period > 0.
}

fn setup(
    mut commands: Commands,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    timer: Res<GpuTimer>,
) {
    let period_ns = f64::from(queue.get_timestamp_period());
    // Follow Bevy 0.20.1's macOS workaround for presentation flicker (bevy#22257).
    let available = supported(device.features(), period_ns) && !cfg!(target_os = "macos");
    {
        let mut state = timer.0.lock().unwrap();
        state.supported = available;
        state.draws = default();
        state.session += 1;
        state.in_flight = None;
        state.samples = Samples::default();
    }
    if !available {
        commands.remove_resource::<Queries>();
        info!("GPU frame timing unsupported on this rendering device");
        return;
    }
    let device = device.wgpu_device();
    let buffer = |usage| {
        device.create_buffer(&BufferDescriptor {
            label: Some("GPU frame timestamps"),
            size: BYTES,
            usage,
            mapped_at_creation: false,
        })
    };
    commands.insert_resource(Queries {
        set: device.create_query_set(&QuerySetDescriptor {
            label: Some("GPU frame"),
            ty: QueryType::Timestamp,
            count: 2,
        }),
        resolve: buffer(BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC),
        readback: buffer(BufferUsages::COPY_DST | BufferUsages::MAP_READ),
        period_ns,
        recording: None,
    });
}

fn begin(
    timer: Res<GpuTimer>,
    queries: Option<ResMut<Queries>>,
    device: Res<RenderDevice>,
    mut pending: ResMut<PendingCommandBuffers>,
) {
    let Some(mut queries) = queries else { return };
    queries.recording = timer.start();
    if queries.recording.is_none() {
        return;
    }
    let mut encoder = device.create_command_encoder(&default());
    encoder.write_timestamp(&queries.set, 0);
    pending.push_encoder(encoder, "GPU frame start");
}

fn end(
    timer: Res<GpuTimer>,
    queries: Option<ResMut<Queries>>,
    device: Res<RenderDevice>,
    mut pending: ResMut<PendingCommandBuffers>,
) {
    let Some(mut queries) = queries else { return };
    let Some(session) = queries.recording.take() else {
        return;
    };
    let mut encoder = device.create_command_encoder(&default());
    encoder.write_timestamp(&queries.set, 1);
    encoder.resolve_query_set(&queries.set, 0..2, &queries.resolve, 0);
    encoder.copy_buffer_to_buffer(&queries.resolve, 0, &queries.readback, 0, BYTES);
    let readback = queries.readback.clone();
    let timer = timer.clone();
    let period = queries.period_ns;
    encoder.map_buffer_on_submit(&queries.readback, MapMode::Read, .., move |result| {
        let ms = result.ok().and_then(|_| {
            let time = readback
                .get_mapped_range(..)
                .ok()
                .and_then(|data| elapsed_ms(&data, period));
            readback.unmap();
            time
        });
        timer.complete(session, ms);
    });
    pending.push_encoder(encoder, "GPU frame end");
}

fn elapsed_ms(bytes: &[u8], period_ns: f64) -> Option<f64> {
    let start = u64::from_le_bytes(bytes.get(..8)?.try_into().ok()?);
    let end = u64::from_le_bytes(bytes.get(8..)?.try_into().ok()?);
    let ticks = end.checked_sub(start)?;
    (ticks > 0).then_some(ticks as f64 * period_ns / 1e6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_encoder_queries_and_a_valid_period() {
        let both = Features::TIMESTAMP_QUERY | Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        assert!(supported(both, 1.));
        assert!(!supported(Features::TIMESTAMP_QUERY, 1.));
        assert!(!supported(both, 0.));
        assert!(!supported(both, f64::NAN));
    }

    #[test]
    fn subtracts_integer_ticks_before_scaling_and_rejects_bad_samples() {
        let start = u64::MAX - 2_500_001;
        let pair = [start.to_le_bytes(), (start + 2_500_000).to_le_bytes()].concat();
        assert_eq!(elapsed_ms(&pair, 0.5), Some(1.25));
        assert_eq!(elapsed_ms(&pair[..15], 1.), None);
        assert_eq!(elapsed_ms(&[0; 16], 1.), None);
        assert_eq!(
            elapsed_ms(&[1_u64.to_le_bytes(), 0_u64.to_le_bytes()].concat(), 1.),
            None
        );
    }

    #[test]
    fn windows_drop_late_samples_and_never_repeat_stale_measurements() {
        let timer = GpuTimer::default();
        assert_eq!(timer.take_window(), GpuFrameTime::Unsupported);
        timer.0.lock().unwrap().supported = true;
        assert_eq!(timer.start(), None);
        timer.set_enabled(true);
        let id = timer.start().unwrap();
        assert_eq!(timer.start(), None);
        timer.complete(id, Some(1.));
        timer.complete(timer.start().unwrap(), Some(4.));
        assert_eq!(timer.take_window(), GpuFrameTime::Measured(2.5));
        assert_eq!(timer.take_window(), GpuFrameTime::Waiting);
        timer.complete(timer.start().unwrap(), None);
        assert_eq!(timer.take_window(), GpuFrameTime::Unavailable);
        let stale = timer.start().unwrap();
        timer.set_enabled(false);
        timer.set_enabled(true);
        assert_eq!(timer.start(), None);
        timer.complete(stale, Some(3.));
        assert_ne!(timer.start().unwrap(), stale);
        assert_eq!(timer.take_window(), GpuFrameTime::Waiting);
    }
}
