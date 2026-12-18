// Synthetic core only. Does not start desktop, network, tray or transfer workers.
use nyor::{Health, Probe};
fn main() {
    let mut probes: [Health; 3] = Default::default();
    let start = std::time::Instant::now();
    for t in 0..100000 {
        for probe in &mut probes {
            probe.add(
                t,
                if t % 91 == 0 {
                    Probe::Timeout
                } else {
                    Probe::Reply((t % 42) as u32)
                },
            );
            std::hint::black_box((probe.stats(60).score(), probe.stats(300).loss()));
        }
    }
    println!(
        "100000 three-target rounds in {:?}, {:.2} microseconds per round",
        start.elapsed(),
        start.elapsed().as_secs_f64() * 10.
    );
}
