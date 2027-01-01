//! Inspect the opaque phase's GPU-generated multi-draw commands after culling.
use super::*;
use bevy::{
    core_pipeline::core_3d::Opaque3d,
    render::batching::gpu_preprocessing::{
        GpuPreprocessingSupport, IndirectBatchSet, IndirectParametersBuffers,
        IndirectParametersIndexed, IndirectParametersNonIndexed,
    },
};
use std::any::TypeId;

#[derive(Default, Debug, PartialEq)]
pub struct DrawCounts {
    pub calls: usize,
    pub draws: u64,
    pub triangles: u64,
}

#[derive(Default)]
pub(super) struct Readback {
    requested: bool,
    busy: bool,
    result: Option<DrawCounts>,
}

impl GpuTimer {
    /// Consume the previous snapshot and schedule one fresh sample per HUD refresh.
    pub fn request_draws(&self) -> Option<DrawCounts> {
        let mut state = self.0.lock().unwrap();
        state.draws.requested = state.enabled;
        state.draws.result.take()
    }
}

// Each class occupies two adjacent regions in the staging buffer: batch sets,
// then commands. Only read the active prefix of each GPU allocation.
#[derive(Clone, Copy)]
struct Layout {
    sets: usize,
    slots: usize,
    stride: usize,
}

impl Layout {
    fn sizes(self) -> [usize; 2] {
        [
            self.sets * size_of::<IndirectBatchSet>(),
            self.slots * self.stride,
        ]
    }
}

pub(super) fn capture(
    timer: Res<GpuTimer>,
    device: Res<RenderDevice>,
    support: Option<Res<GpuPreprocessingSupport>>,
    buffers: Option<Res<IndirectParametersBuffers>>,
    mut pending: ResMut<PendingCommandBuffers>,
) {
    let Some(phase) = buffers
        .as_deref()
        .and_then(|b| b.get(&TypeId::of::<Opaque3d>()))
    else {
        return;
    };
    if !support.is_some_and(|s| s.is_culling_supported())
        || !device
            .features()
            .contains(Features::MULTI_DRAW_INDIRECT_COUNT)
    {
        return;
    }
    let mut state = timer.0.lock().unwrap();
    if !state.draws.requested || state.draws.busy {
        return;
    }
    state.draws.requested = false;
    let layouts = [
        Layout {
            sets: phase.batch_set_count(true),
            slots: phase.indexed.batch_count(),
            stride: size_of::<IndirectParametersIndexed>(),
        },
        Layout {
            sets: phase.batch_set_count(false),
            slots: phase.non_indexed.batch_count(),
            stride: size_of::<IndirectParametersNonIndexed>(),
        },
    ];
    let sizes = layouts.map(Layout::sizes).into_iter().flatten();
    let size = sizes.clone().sum::<usize>() as u64;
    if size == 0 {
        state.draws.result = Some(DrawCounts::default());
        return;
    }
    let sources = [
        phase.indexed.batch_sets_buffer(),
        phase.indexed.data_buffer(),
        phase.non_indexed.batch_sets_buffer(),
        phase.non_indexed.data_buffer(),
    ];
    if size > device.limits().max_buffer_size
        || sources.iter().zip(sizes.clone()).any(|(src, len)| {
            len > 0
                && !src.is_some_and(|b| {
                    b.size() >= len as u64 && b.usage().contains(BufferUsages::COPY_SRC)
                })
        })
    {
        return;
    }
    state.draws.busy = true;
    let session = state.session;
    drop(state);

    let staging = device.wgpu_device().create_buffer(&BufferDescriptor {
        label: Some("Opaque draw counters"),
        size,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&default());
    let mut offset = 0;
    for (src, len) in sources.into_iter().zip(sizes) {
        if len > 0 {
            encoder.copy_buffer_to_buffer(src.unwrap(), 0, &staging, offset, len as u64);
            offset += len as u64;
        }
    }
    let data = staging.clone();
    let timer = timer.clone();
    encoder.map_buffer_on_submit(&staging, MapMode::Read, .., move |status| {
        let result = status.ok().and_then(|_| {
            let counts = data
                .get_mapped_range(..)
                .ok()
                .and_then(|bytes| decode(&bytes, layouts));
            data.unmap();
            counts
        });
        let mut state = timer.0.lock().unwrap();
        if state.session == session {
            state.draws.result = result;
            state.draws.busy = false;
        }
    });
    pending.push_encoder(encoder, "Opaque draw counters");
}

fn pair(bytes: &[u8]) -> Option<(u32, u32)> {
    Some((
        u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?),
        u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?),
    ))
}

fn decode(mut bytes: &[u8], layouts: [Layout; 2]) -> Option<DrawCounts> {
    let mut counts = DrawCounts::default();
    for layout in layouts {
        let [headers, commands] = layout.sizes();
        let (sets, rest) = bytes.split_at_checked(headers)?;
        let (data, rest) = rest.split_at_checked(commands)?;
        bytes = rest;
        // The shader compacts each batch set separately. Gaps contain stale commands.
        for set in sets.as_chunks::<{ size_of::<IndirectBatchSet>() }>().0 {
            let (count, base) = pair(set)?;
            let end = base.checked_add(count)? as usize;
            if end > layout.slots {
                return None;
            }
            counts.calls += 1;
            counts.draws += u64::from(count);
            for slot in base as usize..end {
                // Both indirect layouts start with element count and instance count.
                let (elements, instances) = pair(&data[slot * layout.stride..])?;
                let triangles = u64::from(elements / 3) * u64::from(instances);
                counts.triangles = counts.triangles.checked_add(triangles)?;
            }
        }
    }
    Some(counts)
}

#[test]
fn counts_compacted_batches_and_instanced_triangle_lists() {
    let layouts = [
        Layout {
            sets: 2,
            slots: 3,
            stride: 20,
        },
        Layout {
            sets: 1,
            slots: 1,
            stride: 16,
        },
    ];
    let words: [u32; 25] = [
        1, 0, 1, 2, 36, 1, 0, 0, 0, 999, 999, 0, 0, 0, 36, 2, 0, 0, 0, 1, 0, 5850, 4, 0, 0,
    ];
    let mut bytes: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
    assert_eq!(
        decode(&bytes, layouts),
        Some(DrawCounts {
            calls: 3,
            draws: 3,
            triangles: 7836
        })
    );
    assert_eq!(decode(&bytes[..99], layouts), None);
    bytes[0] = 4;
    assert_eq!(decode(&bytes, layouts), None);
}

#[test]
fn multi_draw_counts_commands_separately_and_skips_culled_slots() {
    let layouts = [
        Layout {
            sets: 1,
            slots: 3,
            stride: size_of::<IndirectParametersIndexed>(),
        },
        Layout {
            sets: 0,
            slots: 0,
            stride: size_of::<IndirectParametersNonIndexed>(),
        },
    ];
    let words: [u32; 17] = [2, 0, 36, 1, 0, 0, 0, 36, 2, 0, 0, 0, 36, 99, 0, 0, 0];
    let mut bytes: Vec<_> = words.into_iter().flat_map(u32::to_le_bytes).collect();
    assert_eq!(
        decode(&bytes, layouts),
        Some(DrawCounts {
            calls: 1,
            draws: 2,
            triangles: 36
        })
    );
    bytes[0] = 0;
    assert_eq!(
        decode(&bytes, layouts),
        Some(DrawCounts {
            calls: 1,
            draws: 0,
            triangles: 0
        })
    );
}
