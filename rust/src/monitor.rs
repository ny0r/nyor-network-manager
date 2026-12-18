use nyor::{matches_game, Probe};
use std::{
    net::Ipv4Addr,
    sync::{
        mpsc::{sync_channel, Receiver},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use sysinfo::{Networks, ProcessRefreshKind, ProcessesToUpdate, System};
use windows_sys::Win32::{
    Foundation::{GetLastError, INVALID_HANDLE_VALUE},
    NetworkManagement::IpHelper::*,
};
fn ping(ip: Ipv4Addr, timeout: u32) -> Probe {
    // SAFETY: the handle stays local to this synchronous call. An aligned 256-byte
    // buffer covers the reply header, four payload bytes and ICMP error data.
    unsafe {
        let handle = IcmpCreateFile();
        if handle == INVALID_HANDLE_VALUE {
            return Probe::Error;
        }
        let mut buf = [0u64; 32];
        let payload = *b"NYOR";
        let count = IcmpSendEcho(
            handle,
            u32::from_ne_bytes(ip.octets()),
            payload.as_ptr().cast(),
            4,
            std::ptr::null(),
            buf.as_mut_ptr().cast(),
            256,
            timeout,
        );
        let result = if count == 0 {
            if GetLastError() == IP_REQ_TIMED_OUT {
                Probe::Timeout
            } else {
                Probe::Error
            }
        } else {
            let r = &*buf.as_ptr().cast::<ICMP_ECHO_REPLY>();
            match r.Status {
                IP_SUCCESS => Probe::Reply(r.RoundTripTime),
                IP_REQ_TIMED_OUT => Probe::Timeout,
                _ => Probe::Error,
            }
        };
        IcmpCloseHandle(handle);
        result
    }
}
#[derive(Clone)]
pub struct Config {
    pub router: Ipv4Addr,
    pub games: String,
    pub timeout: u32,
    pub adapter: String,
    pub profiles: Vec<nyor::prefs::Profile>,
    pub csv: Option<std::path::PathBuf>,
}
pub struct Round {
    pub at: u64,
    pub metrics: [Option<f64>; 4],
    pub cfg: Config,
    pub probes: [Probe; 3],
    pub rates: Option<[f64; 2]>,
    pub game: Option<String>,
    pub adapters: Vec<String>,
}
pub fn start(settings: Arc<Mutex<Config>>, start: Instant) -> Receiver<Round> {
    let (tx, rx) = sync_channel(3);
    thread::spawn(move || {
        let mut system = System::new();
        let mut nets = Networks::new_with_refreshed_list();
        let mut prev = Instant::now();
        let mut gpu = crate::gpu::Gpu::open();
        system.refresh_cpu_usage();
        // A bounded channel per destination keeps at most one request in flight.
        let workers = [0, 1, 2].map(|_| {
            let (send, requests) = sync_channel::<(Ipv4Addr, u32)>(1);
            let (responses, recv) = sync_channel(1);
            thread::spawn(move || {
                while let Ok((ip, timeout)) = requests.recv() {
                    if responses.send(ping(ip, timeout)).is_err() {
                        break;
                    }
                }
            });
            (send, recv)
        });
        let mut first = true;
        loop {
            let tick = Instant::now();
            let cfg = settings.lock().unwrap().clone();
            let ips = [
                cfg.router,
                Ipv4Addr::new(1, 1, 1, 1),
                Ipv4Addr::new(8, 8, 8, 8),
            ];
            for ((send, _), ip) in workers.iter().zip(ips) {
                let _ = send.send((ip, cfg.timeout));
            }
            let probes = std::array::from_fn(|i| workers[i].1.recv().unwrap_or(Probe::Error));
            system.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing(),
            );
            let running = system
                .processes()
                .values()
                .map(|p| p.name().to_string_lossy())
                .collect::<Vec<_>>();
            let game = cfg
                .profiles
                .iter()
                .find_map(|p| running.iter().find(|n| matches_game(&p.process, n)))
                .or_else(|| running.iter().find(|n| matches_game(&cfg.games, n)))
                .map(|n| n.to_string());
            system.refresh_cpu_usage();
            system.refresh_memory();
            let metrics = [
                (!first).then(|| system.global_cpu_usage() as f64),
                (system.total_memory() > 0)
                    .then(|| 100. * system.used_memory() as f64 / system.total_memory() as f64),
                gpu.as_mut().and_then(|g| g.sample()),
                cfg.csv.as_deref().and_then(nyor::frames::read),
            ];
            first = false;
            nets.refresh(true);
            let dt = prev.elapsed().as_secs_f64();
            prev = Instant::now();
            let mut adapters: Vec<_> = nets.iter().map(|(name, _)| name.clone()).collect();
            adapters.sort();
            let mut sum = [0., 0.];
            let mut found = false;
            for (name, n) in &nets {
                if cfg.adapter.is_empty() || *name == cfg.adapter {
                    found = true;
                    sum[0] += n.received() as f64;
                    sum[1] += n.transmitted() as f64;
                }
            }
            let rates = (found && dt > 0.25).then(|| sum.map(|v| v * 8. / dt / 1e6));
            if tx
                .send(Round {
                    metrics,
                    cfg,
                    at: start.elapsed().as_secs(),
                    probes,
                    rates,
                    adapters,
                    game,
                })
                .is_err()
            {
                break;
            }
            thread::sleep(Duration::from_secs(1).saturating_sub(tick.elapsed()));
        }
    });
    rx
}
