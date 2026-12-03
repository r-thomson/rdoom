//! The fixed-rate clock that decides when the simulation runs a tic.

use std::time::{Duration, Instant};

/// The length of one tic.
const TIC: Duration = Duration::from_nanos(1_000_000_000 / playsim::TIC_RATE as u64);

/// The most tics run in one call to `TicClock::advance`. After a stall, the
/// game slows down rather than running a burst of tics to catch up.
const MAX_TICS_PER_ADVANCE: u32 = 4;

/// Determines when game tics should run as real time passes.
#[derive(Debug, Default)]
pub struct TicClock {
	last: Option<Instant>,
	since_last_tic: Duration,
}

impl TicClock {
	/// Moves the clock forward to `now` and returns how many tics to run.
	///
	/// The first call starts the clock and returns 0. Tics past
	/// `MAX_TICS_PER_ADVANCE` are dropped, not carried over.
	pub fn advance(&mut self, now: Instant) -> u32 {
		if let Some(last) = self.last {
			debug_assert!(now >= last, "time went backwards by {:?}", last - now);
			self.since_last_tic += now.saturating_duration_since(last);
		}
		self.last = Some(now);

		let since_last_tic_ns = self.since_last_tic.as_nanos();
		let tic_ns = TIC.as_nanos();
		self.since_last_tic = Duration::from_nanos((since_last_tic_ns % tic_ns) as u64);
		(since_last_tic_ns / tic_ns).min(MAX_TICS_PER_ADVANCE.into()) as u32
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn first_advance_runs_nothing() {
		let mut clock = TicClock::default();
		assert_eq!(clock.advance(Instant::now()), 0);
	}

	#[test]
	fn runs_whole_tics_and_keeps_remainder() {
		let start = Instant::now();
		let mut clock = TicClock::default();
		clock.advance(start);

		assert_eq!(clock.advance(start + TIC.mul_f64(0.5)), 0);
		assert_eq!(clock.advance(start + TIC.mul_f64(2.5)), 2);
		assert_eq!(clock.advance(start + TIC.mul_f64(3.0)), 1);
	}

	#[test]
	fn drops_tics_after_a_stall() {
		let start = Instant::now();
		let mut clock = TicClock::default();
		clock.advance(start);

		let resumed = start + Duration::from_secs(1);
		assert_eq!(clock.advance(resumed), MAX_TICS_PER_ADVANCE);
		assert_eq!(clock.advance(resumed + TIC), 1);
	}
}
