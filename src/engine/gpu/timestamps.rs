use std::sync::mpsc::{self, Receiver};

const COUNT: u32 = 10;
const BYTES: u64 = COUNT as u64 * 8;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct PassTimes {
    pub world_ms: f64,
    pub shadow_ms: f64,
    pub bloom_ms: f64,
    pub composite_ms: f64,
}

pub(super) struct Timestamps {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readback: wgpu::Buffer,
    pending: Option<(Receiver<bool>, bool, bool)>,
    pub latest: Option<PassTimes>,
}

impl Timestamps {
    pub fn new(device: &wgpu::Device) -> Option<Self> {
        device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY)
            .then(|| {
                let buffer = |label, usage| {
                    device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some(label),
                        size: BYTES,
                        usage,
                        mapped_at_creation: false,
                    })
                };
                Self {
                    queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                        label: Some("native-pass-timestamps"),
                        ty: wgpu::QueryType::Timestamp,
                        count: COUNT,
                    }),
                    resolve: buffer(
                        "native-query-resolve",
                        wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                    ),
                    readback: buffer(
                        "native-query-readback",
                        wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    ),
                    pending: None,
                    latest: None,
                }
            })
    }

    pub fn poll(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let _ = device.poll(wgpu::PollType::Poll);
        if let Some((rx, bloom, shadow)) = &self.pending
            && let Ok(mapped) = rx.try_recv()
        {
            if mapped && let Ok(bytes) = self.readback.get_mapped_range(..) {
                let ticks: &[u64] = bytemuck::cast_slice(&bytes);
                let period = queue.get_timestamp_period() as f64 / 1_000_000.0;
                let elapsed = |i: usize| ticks[i + 1].saturating_sub(ticks[i]) as f64 * period;
                self.latest = Some(PassTimes {
                    world_ms: elapsed(0),
                    shadow_ms: if *shadow { elapsed(8) } else { 0.0 },
                    bloom_ms: if *bloom { elapsed(2) + elapsed(4) } else { 0.0 },
                    composite_ms: elapsed(6),
                });
            }
            if mapped {
                self.readback.unmap();
            }
            self.pending = None;
        }
    }

    pub fn ready(&self) -> bool {
        self.pending.is_none()
    }

    pub fn writes(&self, start: u32) -> wgpu::RenderPassTimestampWrites<'_> {
        wgpu::RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(start),
            end_of_pass_write_index: Some(start + 1),
        }
    }

    pub fn resolve(&self, encoder: &mut wgpu::CommandEncoder) {
        // Resolve offsets must be 256-byte aligned. Unwritten optional bloom
        // queries resolve to zero and are ignored when the effect is disabled.
        encoder.resolve_query_set(&self.queries, 0..COUNT, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.readback, 0, BYTES);
    }

    pub fn map(&mut self, bloom: bool, shadow: bool) {
        let (tx, rx) = mpsc::channel();
        self.readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.send(result.is_ok());
            });
        self.pending = Some((rx, bloom, shadow));
    }
}
