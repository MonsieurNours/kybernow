//! Ce qu'on mesure, et la ligne qui le dit (simulation et banc réel).

/// Une session, ou la moyenne de plusieurs.
#[derive(Default, Clone, Copy)]
pub struct Outcome {
    pub shown: f64,
    pub p50: f64,
    pub p95: f64,
    pub max: f64,
    pub stops: f64,
    pub stopped: f64,
    pub asked: f64,
    pub received: f64,
    pub sound_p95: f64,
    pub sound_lost: f64,
    /// Son absent plus de 100 ms, par minute.
    pub sound_cuts: f64,
    pub control_p95: f64,
    pub skipped: f64,
    pub keys: f64,
    pub neighbour: f64,
}

impl Outcome {
    /// `shown` : l'instant où chaque image s'est affichée (s, depuis le début
    /// de la mesure) et son retard (ms).
    pub fn of_pictures(shown: &[(f64, f64)], seconds: f64, fps: f64) -> Self {
        let mut late: Vec<f64> = shown.iter().map(|s| s.1).collect();
        let (stops, stopped) = stops(shown.iter().map(|s| s.0), seconds);
        Self {
            shown: shown.len() as f64 * 100.0 / (seconds * fps),
            p50: percentile(&mut late, 0.5),
            p95: percentile(&mut late, 0.95),
            max: percentile(&mut late, 1.0),
            stops: stops * 60.0 / seconds,
            stopped: stopped * 60.0 / seconds,
            ..Self::default()
        }
    }

    fn fields(&mut self) -> [&mut f64; 15] {
        [
            &mut self.shown, &mut self.p50, &mut self.p95, &mut self.max, &mut self.stops, &mut self.stopped,
            &mut self.asked, &mut self.received, &mut self.sound_p95, &mut self.sound_lost, &mut self.sound_cuts, &mut self.control_p95,
            &mut self.skipped, &mut self.keys, &mut self.neighbour,
        ]
    }

    pub fn mean(runs: &[Self]) -> Self {
        let mut mean = Self::default();
        for mut run in runs.iter().copied() {
            for (m, r) in mean.fields().into_iter().zip(run.fields()) {
                *m += *r / runs.len() as f64;
            }
        }
        mean
    }

    pub fn line(&self, neighbour: bool) -> String {
        let mut line = format!(
            "montrées {:>5.1} % | retard {:>5.1} p95 {:>6.1} max {:>5.0} ms | arrêts {:>5.1}/min {:>4.1} s/min | \
             débit demandé {:>5.1} reçu {:>5.1} Mbit/s | son p95 {:>6.1} ms perdu {:>4.1} % coupures {:>4.1}/min | contrôle p95 {:>6.1} ms | \
             sautées {:>5.1}/min clés {:>4.1}/min",
            self.shown, self.p50, self.p95, self.max, self.stops, self.stopped, self.asked, self.received,
            self.sound_p95, self.sound_lost, self.sound_cuts, self.control_p95, self.skipped, self.keys,
        );
        if neighbour {
            line += &format!(" | voisin {:>4.1} Mbit/s", self.neighbour);
        }
        line
    }
}

/// Les attentes de plus de 100 ms entre deux arrivées, et leur durée (s).
pub fn stops(arrivals: impl Iterator<Item = f64>, seconds: f64) -> (f64, f64) {
    let (mut stops, mut stopped, mut last) = (0.0, 0.0, 0.0);
    for at in arrivals.chain([seconds]) {
        if at - last > 0.1 {
            stops += 1.0;
            stopped += at - last;
        }
        last = at;
    }
    (stops, stopped)
}

pub fn percentile(values: &mut [f64], p: f64) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(((values.len().max(1) - 1) as f64 * p) as usize).copied().unwrap_or(f64::NAN)
}
