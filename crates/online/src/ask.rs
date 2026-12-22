//! Asks a site, and waits when it is busy (FR-IMP-11).

use std::time::{Duration, Instant};

use chesson_import::Cancel;
use chesson_net::{Answer, Client, NetError, Request, Site};

use crate::{OnlineError, Run};

const MINUTE: Duration = Duration::from_mins(1);
const LONGEST: Duration = Duration::from_mins(30);
/// After this many failures in a row the sync gives up.
const TRIES: u32 = 10;

/// Sends a request for someone who waits for the answer, so once only, and not while the site wants to be left alone.
pub(crate) fn ask_once(
    client: &Client,
    request: Request,
    cancel: &Cancel,
) -> Result<Answer, OnlineError> {
    let site = request.site();
    let busy = OnlineError::Site {
        site,
        reason: "it is busy. Try again in a few minutes".to_owned(),
    };
    let rests = client.rests_until(site);
    if rests.is_some_and(|until| until > Instant::now()) {
        return Err(busy);
    }
    let answer = client
        .get(request, &|| cancel.is_cancelled())
        .map_err(|e| OnlineError::from_net(site, e))?;
    if let Some(rest) = rest(&answer, 1) {
        client.rest(site, Instant::now() + rest);
        return Err(busy);
    }
    Ok(answer)
}

impl Run<'_> {
    /// Sends a request, again and again while the site is busy or can't be reached. The answer has what was asked for,
    /// says that it hasn't changed (304), or that there is no such thing (404 and 410).
    pub(crate) fn ask(&mut self, request: &Request) -> Result<Answer, OnlineError> {
        let site = request.site();
        let mut failures = 0;
        loop {
            // It may have told another sync, or this one before it was paused.
            self.wait_for_rest(site);
            let cancel = self.cancel;
            let (error, asked) = match self.client.get(request.clone(), &|| cancel.is_cancelled()) {
                Ok(answer) if matches!(answer.status, 200 | 304 | 404 | 410) => return Ok(answer),
                Ok(answer) => {
                    let reason = format!("it answered with error {}", answer.status);
                    let error = OnlineError::Site { site, reason };
                    if !is_passing(answer.status) {
                        return Err(error);
                    }
                    (error, rest(&answer, failures + 1))
                }
                Err(e @ NetError::Unreachable { .. }) => (OnlineError::from_net(site, e), None),
                Err(e) => return Err(OnlineError::from_net(site, e)),
            };
            failures += 1;
            if failures == TRIES {
                return Err(error);
            }
            match asked {
                Some(rest) => self.client.rest(site, self.clock.instant() + rest),
                None => self.wait(pause(failures, None)),
            }
        }
    }

    fn wait_for_rest(&mut self, site: Site) {
        let until = self.client.rests_until(site);
        let left = until.map(|until| until.saturating_duration_since(self.clock.instant()));
        if let Some(left) = left.filter(|left| !left.is_zero()) {
            // The player sees whole seconds.
            self.wait(Duration::from_secs(
                left.as_secs() + u64::from(left.subsec_nanos() > 0),
            ));
        }
    }

    fn wait(&mut self, time: Duration) {
        self.report.waiting = Some(self.clock.now() + time);
        self.tell();
        let (client, cancel) = (self.client, self.cancel);
        // The next request then says why.
        let stop = || cancel.is_cancelled() || client.is_offline();
        self.clock.wait(time, &stop);
        self.report.waiting = None;
        self.tell();
    }
}

/// Whether the same request can work later.
fn is_passing(status: u16) -> bool {
    status == 429 || status >= 500
}

/// How long the site wants to be left alone, if it says so. `failures` counts this answer and those right before it.
fn rest(answer: &Answer, failures: u32) -> Option<Duration> {
    let asks = answer.status == 429 || (is_passing(answer.status) && answer.retry_after.is_some());
    asks.then(|| pause(failures, answer.retry_after))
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
