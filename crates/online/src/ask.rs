//! Asks a site, and waits when it is busy (FR-IMP-11).

use std::time::Duration;

use chesson_net::{Answer, Request};

use crate::{OnlineError, Run};

const MINUTE: Duration = Duration::from_mins(1);
const LONGEST: Duration = Duration::from_mins(30);
/// After this many failures in a row the sync gives up.
const TRIES: u32 = 10;

impl Run<'_> {
    /// Sends a request, again and again while the site is busy or can't be reached. The answer has what was asked for,
    /// says that it hasn't changed (304), or that there is no such thing (404 and 410).
    pub(crate) fn ask(&mut self, request: &Request) -> Result<Answer, OnlineError> {
        let site = request.site();
        let mut failures = 0;
        loop {
            let cancel = self.sync.cancel;
            let (error, asked) = match self
                .sync
                .client
                .get(request.clone(), &|| cancel.is_cancelled())
            {
                Ok(answer) if matches!(answer.status, 200 | 304 | 404 | 410) => return Ok(answer),
                Ok(answer) => {
                    let reason = format!("it answered with error {}", answer.status);
                    let error = OnlineError::Site { site, reason };
                    if !is_passing(answer.status) {
                        return Err(error);
                    }
                    (error, answer.retry_after)
                }
                Err(e) => match OnlineError::from_net(site, e) {
                    error @ OnlineError::Site { .. } => (error, None),
                    error => return Err(error),
                },
            };
            failures += 1;
            if failures == TRIES {
                return Err(error);
            }
            self.wait(pause(failures, asked));
        }
    }

    fn wait(&mut self, time: Duration) {
        self.report.progress.waiting = Some(time);
        self.tell();
        let (client, cancel) = (self.sync.client, self.sync.cancel);
        // The next request then says why.
        let stop = || cancel.is_cancelled() || client.is_offline();
        self.sync.clock.wait(time, &stop);
        self.report.progress.waiting = None;
        self.tell();
    }
}

/// Whether the same request can work later.
fn is_passing(status: u16) -> bool {
    status == 429 || status >= 500
}

/// How long to wait after so many failures in a row. Both sites ask for at least a minute.
fn pause(failures: u32, asked: Option<Duration>) -> Duration {
    let own = MINUTE * 2_u32.pow(failures - 1);
    asked.map_or(own.min(LONGEST), |asked| asked.max(MINUTE))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifies: FR-IMP-11
    #[test]
    fn each_wait_is_twice_as_long_unless_the_site_says_how_long() {
        let minutes: Vec<u64> = (1..TRIES).map(|n| pause(n, None).as_secs() / 60).collect();
        assert_eq!(minutes, [1, 2, 4, 8, 16, 30, 30, 30, 30]);
        assert_eq!(pause(3, Some(Duration::from_secs(5))), MINUTE);
        assert_eq!(pause(1, Some(Duration::from_hours(2))).as_secs(), 7200);
    }
}
