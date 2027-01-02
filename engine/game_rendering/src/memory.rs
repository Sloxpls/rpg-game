//! Memory of the process, the renderer and the graphics card, for a diagnostics display.
//! RAM needs Bevy's `SystemInformationDiagnosticsPlugin`.
use crate::gpu_time::GpuTimer;
use bevy::{
    diagnostic::{DiagnosticsStore, SystemInformationDiagnosticsPlugin as SystemInfo},
    ecs::system::SystemParam,
    prelude::*,
    render::renderer::{RenderAdapterInfo, RenderDevice},
};
use std::{
    process::{Command, Stdio},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[derive(SystemParam)]
pub struct Metrics<'w, 's> {
    pub gpu: Res<'w, GpuTimer>,
    diagnostics: Option<Res<'w, DiagnosticsStore>>,
    device: Option<Res<'w, RenderDevice>>,
    adapter: Option<Res<'w, RenderAdapterInfo>>,
    sampler: Local<'s, Sampler>,
}

#[derive(Default)]
struct Sampler {
    task: Option<JoinHandle<Reading>>,
    started: Option<Instant>,
    latest: Option<Reading>,
}

#[derive(Default)]
struct Reading {
    allocated: Option<u64>,
    free_total: Option<(u64, u64)>,
}

impl Metrics<'_, '_> {
    /// Forget the readings while nothing shows them.
    pub fn hide(&mut self) {
        // Leave an outstanding job in place to prevent overlapping probes on rapid toggles.
        self.sampler.started = None;
        self.sampler.latest = None;
    }

    /// Three lines of text. Samples on another thread every two seconds.
    pub fn memory(&mut self) -> String {
        let ram = self
            .diagnostics
            .as_ref()
            .and_then(|store| store.get(&SystemInfo::PROCESS_MEM_USAGE))
            .and_then(|metric| metric.value())
            .filter(|gib| gib.is_finite() && *gib > 0.)
            .map_or_else(
                || "unavailable".into(),
                |gib| format!("{:.0} MiB", gib * 1024.),
            );
        let sampler = &mut *self.sampler;
        if sampler.task.as_ref().is_some_and(JoinHandle::is_finished) {
            let result = sampler.task.take().unwrap().join().unwrap_or_default();
            if sampler.started.is_some() {
                sampler.latest = Some(result);
            }
        }
        if sampler.task.is_none()
            && sampler
                .started
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(2))
        {
            sampler.started = Some(Instant::now());
            if let Some(device) = &self.device {
                let device = RenderDevice::clone(device);
                let bus = self
                    .adapter
                    .as_ref()
                    .filter(|adapter| {
                        adapter.vendor == 0x10de && !adapter.device_pci_bus_id.is_empty()
                    })
                    .map(|adapter| adapter.device_pci_bus_id.clone());
                sampler.task = thread::Builder::new()
                    .name("gpu-memory".into())
                    .spawn(move || Reading {
                        allocated: device
                            .wgpu_device()
                            .generate_allocator_report()
                            .map(|report| report.total_allocated_bytes),
                        free_total: bus.as_deref().and_then(nvidia_memory),
                    })
                    .ok();
            }
            if sampler.task.is_none() {
                sampler.latest = Some(Reading::default());
            }
        }
        let Some(reading) = &sampler.latest else {
            return format!("Game RAM    {ram}\nGPU memory    sampling");
        };
        let alloc = reading.allocated.map_or_else(
            || "unavailable".into(),
            |bytes| format!("{:.0} MiB", bytes as f64 / 1048576.),
        );
        let vram = reading.free_total.map_or_else(
            || "unavailable".into(),
            |(free, total)| format!("{free} / {total} MiB"),
        );
        format!("Game RAM    {ram}\nGPU allocations    {alloc}\nVRAM free / total    {vram}")
    }
}

// Ask the driver about the same physical adapter Bevy uses. This is system-wide.
fn nvidia_memory(bus: &str) -> Option<(u64, u64)> {
    #[cfg(windows)]
    let path =
        std::path::PathBuf::from(std::env::var_os("SystemRoot")?).join("System32/nvidia-smi.exe");
    #[cfg(not(windows))]
    let path = "/usr/bin/nvidia-smi";
    let mut command = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let mut child = command
        .args([
            "--id",
            bus,
            "--query-gpu=memory.free,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = Instant::now();
    while child.try_wait().ok()?.is_none() {
        if start.elapsed() >= Duration::from_secs(2) {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        thread::sleep(Duration::from_millis(25));
    }
    let output = child.wait_with_output().ok()?;
    if !output.status.success() {
        return None;
    }
    parse_memory(std::str::from_utf8(&output.stdout).ok()?)
}

fn parse_memory(text: &str) -> Option<(u64, u64)> {
    let (free, total) = text.trim().split_once(',')?;
    let free = free.trim().parse().ok()?;
    let total = total.trim().parse().ok()?;
    (total > 0 && free <= total).then_some((free, total))
}

#[test]
fn memory_requires_one_valid_adapter_reading() {
    assert_eq!(parse_memory(" 10320, 12288\r\n"), Some((10320, 12288)));
    assert_eq!(parse_memory("0, 12288"), Some((0, 12288)));
    for bad in ["", "N/A, 12288", "1, 0", "10, 5", "5, 6\n3, 4", "-1, 2"] {
        assert_eq!(parse_memory(bad), None);
    }
}
