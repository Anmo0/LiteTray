//! "Measure how much LiteTray uses": samples of LiteTray's own CPU time, memory and handles,
//! taken while the PC is used as usual, turned into a short report (usage.txt). The numbers
//! that matter for a tray app are the idle CPU share and whether handles or memory keep growing.

/// LiteTray's own counters at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    /// Milliseconds since the measurement started.
    pub at_ms: u64,
    /// Kernel + user CPU time so far, in 100 ns units (as Windows reports it).
    pub cpu_100ns: u64,
    pub working_set: u64,
    pub private: u64,
    pub handles: u32,
    pub gdi: u32,
    pub user: u32,
    pub threads: u32,
}

/// CPU used between two samples, as a percent of one core.
pub fn cpu_percent(a: &Sample, b: &Sample) -> f64 {
    let wall = b.at_ms.saturating_sub(a.at_ms) as f64 * 10_000.0; // in 100 ns
    if wall <= 0.0 {
        return 0.0;
    }
    b.cpu_100ns.saturating_sub(a.cpu_100ns) as f64 * 100.0 / wall
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

/// The report: a line per sample and a summary. `cores` turns the one-core share into a share
/// of the whole PC, which is what Task Manager shows.
pub fn report(version: &str, cores: u32, samples: &[Sample]) -> String {
    let mut out = format!("LiteTray {version} usage, measured over {} samples\n\n", samples.len());
    out.push_str("minute   CPU %   memory MB  private MB  handles  GDI  USER  threads\n");
    for (i, s) in samples.iter().enumerate() {
        let cpu = if i == 0 { String::from("    -") } else { format!("{:5.2}", cpu_percent(&samples[i - 1], s)) };
        out.push_str(&format!(
            "{:6}   {cpu}  {:10.1}  {:10.1}  {:7}  {:3}  {:4}  {:7}\n",
            s.at_ms / 60_000,
            mb(s.working_set),
            mb(s.private),
            s.handles,
            s.gdi,
            s.user,
            s.threads
        ));
    }
    let (Some(first), Some(last)) = (samples.first(), samples.last()) else { return out };
    let one_core = cpu_percent(first, last);
    let peak_ws = samples.iter().map(|s| s.working_set).max().unwrap_or(0);
    let peak_private = samples.iter().map(|s| s.private).max().unwrap_or(0);
    out.push_str(&format!(
        "\nAverage CPU: {one_core:.2}% of one core ({:.3}% of the whole PC, {cores} cores)\n",
        one_core / f64::from(cores.max(1))
    ));
    out.push_str(&format!("Peak memory: {:.1} MB in use, {:.1} MB private\n", mb(peak_ws), mb(peak_private)));
    let grew = |a: u32, b: u32| if b > a { format!("+{}", b - a) } else { (i64::from(b) - i64::from(a)).to_string() };
    out.push_str(&format!(
        "From first to last sample: handles {}, GDI {}, USER {}, private memory {:+.1} MB\n",
        grew(first.handles, last.handles),
        grew(first.gdi, last.gdi),
        grew(first.user, last.user),
        mb(last.private) - mb(first.private)
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(at_ms: u64, cpu_100ns: u64, handles: u32) -> Sample {
        Sample { at_ms, cpu_100ns, working_set: 20 << 20, private: 10 << 20, handles, gdi: 30, user: 40, threads: 12 }
    }

    #[test]
    fn cpu_share_of_one_core() {
        // 60 ms of CPU in one minute = 0.1% of one core.
        assert!((cpu_percent(&s(0, 0, 0), &s(60_000, 600_000, 0)) - 0.1).abs() < 1e-9);
        assert_eq!(cpu_percent(&s(5, 0, 0), &s(5, 100, 0)), 0.0, "no time passed");
        assert_eq!(cpu_percent(&s(0, 100, 0), &s(1_000, 50, 0)), 0.0, "never negative");
    }

    #[test]
    fn report_sums_up_the_run() {
        let r = report("1.4.2", 8, &[s(0, 0, 400), s(60_000, 600_000, 401), s(120_000, 1_200_000, 403)]);
        assert!(r.contains("     1    0.10        20.0        10.0      401   30    40       12"), "{r}");
        assert!(r.contains("Average CPU: 0.10% of one core (0.013% of the whole PC, 8 cores)"), "{r}");
        assert!(r.contains("Peak memory: 20.0 MB in use, 10.0 MB private"), "{r}");
        assert!(r.contains("handles +3, GDI 0, USER 0, private memory +0.0 MB"), "{r}");
        assert!(report("1", 1, &[]).ends_with("threads\n"));
    }
}
