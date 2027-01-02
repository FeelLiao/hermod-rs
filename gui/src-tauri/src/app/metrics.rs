use hermod_core::{archive::PackStats, transport::NetworkStats};
use serde::Serialize;
use std::{collections::VecDeque, net::IpAddr};

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    pub elapsed_ms: u64,
    pub average: u64,
    pub peak: u64,
    pub local_ip: Option<IpAddr>,
    pub peer_ip: Option<IpAddr>,
    pub route_hint: Option<IpAddr>,
    pub streams: usize,
    pub congestion: Option<&'static str>,
    pub rtt_ms: Option<f64>,
    pub loss: Option<f64>,
    pub pack: Option<Packing>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Packing {
    pub bytes: u64,
    pub speed: u64,
    pub files: u64,
    pub folders: u64,
    pub skipped_links: u64,
    pub files_per_sec: u64,
    pub current: String,
    pub level: i32,
    pub workers: u32,
}
#[derive(Default, Clone, Copy)]
struct Point {
    ms: u64,
    bytes: u64,
    raw: u64,
    files: u64,
}
#[derive(Default)]
pub struct Meter {
    samples: VecDeque<Point>,
    peak: u64,
}
fn rate(n: u64, ms: u64) -> u64 {
    n.saturating_mul(1000) / ms.max(1)
}
impl Meter {
    pub fn sample(
        &mut self,
        ms: u64,
        bytes: u64,
        pack: Option<PackStats>,
        net: NetworkStats,
    ) -> (u64, Metrics) {
        let p = Point {
            ms,
            bytes,
            raw: pack.as_ref().map_or(0, |a| a.bytes),
            files: pack.as_ref().map_or(0, |a| a.files),
        };
        if self.samples.is_empty() {
            self.samples.push_back(Point::default())
        }
        while self.samples.len() > 1 && ms.saturating_sub(self.samples[1].ms) >= 2000 {
            self.samples.pop_front();
        }
        let prev = self.samples[0];
        let delta = ms.saturating_sub(prev.ms);
        let speed = rate(bytes.saturating_sub(prev.bytes), delta);
        self.peak = self.peak.max(speed);
        self.samples.push_back(p);
        let pack = pack.map(|s| Packing {
            bytes: s.bytes,
            speed: rate(s.bytes.saturating_sub(prev.raw), delta),
            files: s.files,
            folders: s.folders,
            skipped_links: s.skipped_links,
            files_per_sec: rate(s.files.saturating_sub(prev.files), delta),
            current: s.current,
            level: s.level,
            workers: s.workers,
        });
        (
            speed,
            Metrics {
                elapsed_ms: ms,
                average: rate(bytes, ms),
                peak: self.peak,
                local_ip: net.local_ip,
                peer_ip: net.peer_ip,
                route_hint: net.route_hint,
                streams: net.streams,
                congestion: net.congestion,
                rtt_ms: (!net.rtt.is_zero()).then_some(net.rtt.as_secs_f64() * 1000.),
                loss: (net.sent_packets > 0)
                    .then(|| 100. * net.lost_packets as f64 / net.sent_packets as f64),
                pack,
            },
        )
    }
}
#[test]
fn throughput_decays_during_stalls() {
    let mut m = Meter::default();
    for t in 0..=12 {
        let (v, stats) = m.sample(t * 250, 1000 * t.min(4), None, Default::default());
        if t == 12 {
            assert_eq!(v, 0);
            assert_eq!(stats.average, 1333);
            assert_eq!(stats.peak, 4000);
        }
    }
}
