//! Idle auto-stop: stop the server once it has had no game connection for a
//! set time. The timer only sees "how many connections now" at each check,
//! so it is driven by the server monitor and tested with made-up instants.

use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdleState {
    /// At least one game connection is open.
    Active,
    /// No connection; the server stops after `remaining`.
    Idle { remaining: Duration },
    /// The limit is reached: stop the server.
    Expired,
}

#[derive(Debug, Clone)]
pub struct IdleTimer {
    /// Start of the current stretch without connections; `None` while one is open.
    idle_since: Option<Instant>,
}

impl IdleTimer {
    /// A timer for a server that has just started, which counts as idle
    /// until the first connection.
    pub fn new(now: Instant) -> Self {
        Self {
            idle_since: Some(now),
        }
    }

    /// Record the open connection count at `now` and decide. `limit` is read
    /// at every check, so changing the setting applies to a running server;
    /// `None` disables the auto-stop without resetting the idle stretch.
    pub fn observe(&mut self, now: Instant, connections: usize, limit: Option<Duration>) -> IdleState {
        if connections > 0 {
            self.idle_since = None;
            return IdleState::Active;
        }
        let since = *self.idle_since.get_or_insert(now);
        let Some(limit) = limit else {
            return IdleState::Idle {
                remaining: Duration::MAX,
            };
        };
        let idle = now.saturating_duration_since(since);
        if idle >= limit {
            IdleState::Expired
        } else {
            IdleState::Idle {
                remaining: limit - idle,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: Duration = Duration::from_secs(60);

    #[test]
    fn expires_after_the_limit_without_connections() {
        let t0 = Instant::now();
        let mut timer = IdleTimer::new(t0);
        assert_eq!(
            timer.observe(t0 + MIN, 0, Some(5 * MIN)),
            IdleState::Idle { remaining: 4 * MIN }
        );
        assert_eq!(timer.observe(t0 + 5 * MIN, 0, Some(5 * MIN)), IdleState::Expired);
    }

    #[test]
    fn a_connection_resets_the_stretch() {
        let t0 = Instant::now();
        let mut timer = IdleTimer::new(t0);
        assert_eq!(timer.observe(t0 + 4 * MIN, 1, Some(5 * MIN)), IdleState::Active);
        // The game disconnects at minute 6; the five minutes start again there.
        assert_eq!(
            timer.observe(t0 + 6 * MIN, 0, Some(5 * MIN)),
            IdleState::Idle { remaining: 5 * MIN }
        );
        assert_eq!(
            timer.observe(t0 + 10 * MIN, 0, Some(5 * MIN)),
            IdleState::Idle { remaining: MIN }
        );
        assert_eq!(timer.observe(t0 + 11 * MIN, 0, Some(5 * MIN)), IdleState::Expired);
    }

    #[test]
    fn disabled_never_expires_but_keeps_counting() {
        let t0 = Instant::now();
        let mut timer = IdleTimer::new(t0);
        assert!(matches!(
            timer.observe(t0 + 60 * MIN, 0, None),
            IdleState::Idle { .. }
        ));
        // Turning it on later counts the time already spent idle.
        assert_eq!(timer.observe(t0 + 61 * MIN, 0, Some(5 * MIN)), IdleState::Expired);
    }

    #[test]
    fn shortening_the_limit_applies_immediately() {
        let t0 = Instant::now();
        let mut timer = IdleTimer::new(t0);
        assert!(matches!(
            timer.observe(t0 + 3 * MIN, 0, Some(30 * MIN)),
            IdleState::Idle { .. }
        ));
        assert_eq!(timer.observe(t0 + 3 * MIN, 0, Some(2 * MIN)), IdleState::Expired);
    }
}
