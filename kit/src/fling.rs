//! How what a finger throws goes on, as in the applications of Android.
//!
//! Speeds and distances are in logical pixels: 160 to an inch.

use std::collections::VecDeque;
use std::time::Duration;

/// What tells how fast the finger goes, as `VelocityTracker` of Android.
const HORIZON: Duration = Duration::from_millis(100);
const MOST_SAMPLES: usize = 20;
/// A finger that tells nothing for so long has stopped.
const STOPPED: Duration = Duration::from_millis(40);

/// The speeds that throw something, a second.
const LEAST_SPEED: f64 = 50.0;
const TOP_SPEED: f64 = 8000.0;

/// From `OverScroller` of Android: what its view weighs and rubs.
const REACH: f64 = 0.015 * 9.806_65 * 39.37 * 160.0 * 0.84;
/// Where the braking changes, on its curve.
const INFLEXION: f64 = 0.35;
const START_TENSION: f64 = 0.5;
const END_TENSION: f64 = 1.0;

/// How fast the edge that was hit comes back, from `EdgeEffect` of Android.
const STIFFNESS: f64 = 24.66;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// Where a finger that is on the screen went.
#[derive(Debug, Default)]
pub struct Finger {
    /// With the time of each, from any start.
    samples: VecDeque<(Duration, Point)>,
    /// Until the next one touches the screen.
    is_lost: bool,
}

impl Finger {
    pub const fn new() -> Self {
        Self {
            samples: VecDeque::new(),
            is_lost: false,
        }
    }

    pub fn press(&mut self, at: Duration, place: Point) {
        self.is_lost = false;
        self.samples.clear();
        self.samples.push_back((at, place));
    }

    /// Another one came beside it, or something else took it: it throws nothing.
    pub fn lose(&mut self) {
        self.samples.clear();
        self.is_lost = true;
    }

    pub fn go(&mut self, at: Duration, place: Point) {
        if self.is_lost {
            return;
        }
        if self.has_stopped(at) {
            self.samples.clear();
        }
        if self.samples.len() == MOST_SAMPLES {
            self.samples.pop_front();
        }
        self.samples.push_back((at, place));
    }

    /// Its speed as it leaves the screen, a second.
    pub fn release(&self, at: Duration) -> Point {
        if self.has_stopped(at) {
            return Point::default();
        }
        Point {
            x: self.speed(|place| place.x),
            y: self.speed(|place| place.y),
        }
    }

    fn has_stopped(&self, at: Duration) -> bool {
        self.samples
            .back()
            .is_none_or(|&(last, _)| at.saturating_sub(last) > STOPPED)
    }

    /// The slope, at its end, of the parabola that goes best through the samples.
    fn speed(&self, side: impl Fn(Point) -> f64) -> f64 {
        let Some(&(last, _)) = self.samples.back() else {
            return 0.0;
        };
        // The sums of the powers of the times, alone and by the places.
        let mut times = [0.0; 5];
        let mut places = [0.0; 3];
        for &(at, place) in &self.samples {
            let ago = last.saturating_sub(at);
            if ago > HORIZON {
                continue;
            }
            let time = -ago.as_secs_f64();
            for (power, sum) in (0..).zip(&mut times) {
                *sum += time.powi(power);
            }
            for (power, sum) in (0..).zip(&mut places) {
                *sum += side(place) * time.powi(power);
            }
        }
        let [count, t1, t2, t3, t4] = times;
        let [p0, p1, p2] = places;
        let around = t2 - t1 * t1 / count;
        if around <= 0.0 {
            return 0.0;
        }
        let along = p1 - t1 * p0 / count;
        let bend = t3 - t1 * t2 / count;
        let along_square = p2 - t2 * p0 / count;
        let around_square = t4 - t2 * t2 / count;
        let determinant = around * around_square - bend * bend;
        // Two samples, or several at two times, only make a line.
        if count < 3.0 || determinant <= around * around_square * 1e-9 {
            return along / around;
        }
        (along * around_square - bend * along_square) / determinant
    }
}

/// What goes on alone, on one line, once the finger has left it.
#[derive(Clone, Copy, Debug)]
pub struct Fling {
    distance: f64,
    lasts: Duration,
}

impl Fling {
    /// None for a finger too slow to throw anything.
    pub fn new(speed: f64) -> Option<Self> {
        if !speed.is_finite() || speed.abs() < LEAST_SPEED {
            return None;
        }
        let rate = 0.78_f64.ln() / 0.9_f64.ln();
        let weight = (INFLEXION * speed.abs().min(TOP_SPEED) / REACH).ln();
        Some(Self {
            distance: (REACH * (rate / (rate - 1.0) * weight).exp()).copysign(speed),
            lasts: Duration::from_secs_f64((weight / (rate - 1.0)).exp()),
        })
    }

    /// Where it is so long after the start.
    pub fn place(&self, after: Duration) -> f64 {
        self.distance * curve(after.as_secs_f64() / self.lasts.as_secs_f64())
    }

    /// How fast it goes then, a second.
    pub fn speed(&self, after: Duration) -> f64 {
        const NEXT: Duration = Duration::from_millis(1);
        (self.place(after + NEXT) - self.place(after)) / NEXT.as_secs_f64()
    }

    pub fn is_over(&self, after: Duration) -> bool {
        after >= self.lasts
    }
}

/// How far the end of the view is pulled by what hits it, until it is back.
#[derive(Clone, Copy, Debug)]
pub struct Bounce {
    speed: f64,
}

impl Bounce {
    pub fn new(speed: f64) -> Self {
        Self { speed }
    }

    pub fn place(&self, after: Duration) -> f64 {
        let time = after.as_secs_f64();
        self.speed * time * (-STIFFNESS * time).exp()
    }

    pub fn is_over(&self, after: Duration) -> bool {
        after.as_secs_f64() > 1.0 / STIFFNESS && self.place(after).abs() < 0.5
    }
}

/// The part of the way that is done at a part of the time, both from 0 to 1.
fn curve(time: f64) -> f64 {
    if time >= 1.0 {
        return 1.0;
    }
    let first = START_TENSION * INFLEXION;
    let second = 1.0 - END_TENSION * (1.0 - INFLEXION);
    // Both sides grow with this parameter.
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..30 {
        let middle = f64::midpoint(low, high);
        let rest = 1.0 - middle;
        let reached =
            3.0 * middle * rest * (rest * first + middle * second) + middle * middle * middle;
        if reached < time {
            low = middle;
        } else {
            high = middle;
        }
    }
    let rest = 1.0 - low;
    3.0 * low * rest * (rest * START_TENSION + low) + low * low * low
}

/// The time of the pictures of the screen, which come evenly, from that of the
/// calls that draw them, which do not.
#[derive(Clone, Copy, Debug, Default)]
pub struct Beat {
    shown: Duration,
    called: Duration,
    /// Between two pictures, in seconds, from so many calls.
    pace: f64,
    calls: u32,
    /// The last call was not when it was expected.
    is_off: bool,
}

impl Beat {
    /// How far a call moves the pace and the time that is shown, at least.
    const TRUST: f64 = 0.1;

    /// The time to draw at a call. Both are from the same start.
    pub fn next(&mut self, now: Duration) -> Duration {
        let since = now.saturating_sub(self.called).as_secs_f64();
        self.called = now;
        let expected = self.shown.as_secs_f64() + self.pace;
        let late = now.as_secs_f64() - expected;
        if self.calls > 0 && late.abs() > self.pace {
            // Pictures were missed once, or else the screen changed its rate.
            if self.is_off {
                self.pace = since;
            }
            self.is_off = true;
            self.shown = self.shown.max(now);
            return self.shown;
        }
        self.is_off = false;
        self.calls += 1;
        let trust = Self::TRUST.max(1.0 / f64::from(self.calls));
        self.pace += trust * (since - self.pace);
        self.shown = Duration::from_secs_f64((expected + trust * late).max(0.0)).max(self.shown);
        self.shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: f64) -> Duration {
        Duration::from_secs_f64(ms / 1000.0)
    }

    fn thrown(speed: f64) -> Fling {
        let Some(fling) = Fling::new(speed) else {
            panic!("{speed} throws nothing");
        };
        fling
    }

    fn down(y: f64) -> Point {
        Point { x: 0.0, y }
    }

    /// A finger that ends at a speed after an even start, told 120 times a second.
    fn throw(speed: f64, lasts: f64) -> (Finger, f64) {
        let mut finger = Finger::new();
        finger.press(at(0.0), down(0.0));
        let mut time = 0.0;
        while time + 8.333 <= lasts {
            time += 8.333;
            finger.go(at(time), down(speed / 1000.0 * time * time / (2.0 * lasts)));
        }
        (finger, time)
    }

    #[test]
    fn the_speed_is_that_at_the_end() {
        for speed in [600.0, -1500.0, 5000.0] {
            let (finger, end) = throw(speed, 120.0);
            let told = finger.release(at(end + 4.0)).y;
            assert!((told / (speed * end / 120.0) - 1.0).abs() < 0.01, "{told}");
        }
    }

    #[test]
    fn a_finger_that_waits_throws_nothing() {
        let (finger, end) = throw(3000.0, 120.0);
        assert_eq!(finger.release(at(end + 60.0)), Point::default());
    }

    #[test]
    fn what_was_before_a_stop_is_forgotten() {
        let (mut finger, end) = throw(3000.0, 120.0);
        finger.go(at(end + 60.0), down(200.0));
        finger.go(at(end + 70.0), down(201.0));
        let told = finger.release(at(end + 71.0)).y;
        assert!((told - 100.0).abs() < 1.0, "{told}");
    }

    #[test]
    fn a_lost_finger_throws_nothing_until_the_next_one() {
        let (mut finger, end) = throw(3000.0, 120.0);
        finger.lose();
        finger.go(at(end + 8.0), down(900.0));
        finger.go(at(end + 16.0), down(950.0));
        assert_eq!(finger.release(at(end + 17.0)), Point::default());
        finger.press(at(500.0), down(0.0));
        finger.go(at(510.0), down(10.0));
        assert!(finger.release(at(511.0)).y > 900.0);
    }

    #[test]
    fn samples_of_one_time_have_no_speed() {
        let mut finger = Finger::new();
        assert_eq!(finger.release(at(0.0)), Point::default());
        finger.press(at(5.0), down(0.0));
        finger.go(at(5.0), down(10.0));
        assert_eq!(finger.release(at(5.0)), Point::default());
    }

    /// What `OverScroller` of Android 14 answers on a screen of 160 dpi.
    #[test]
    fn it_goes_as_far_and_as_long_as_on_android() {
        for (speed, distance, lasts) in [
            (600.0, 80.0, 381.0),
            (1500.0, 393.0, 748.0),
            (3000.0, 1309.0, 1247.0),
            (5000.0, 3178.0, 1816.0),
        ] {
            let fling = thrown(-speed);
            assert!((fling.place(at(9999.0)) + distance).abs() < 1.0);
            assert!((fling.lasts.as_secs_f64() * 1000.0 - lasts).abs() < 1.0);
            assert!(fling.is_over(at(lasts + 1.0)) && !fling.is_over(at(lasts - 1.0)));
        }
    }

    #[test]
    fn it_leaves_at_the_speed_of_the_finger_and_only_brakes() {
        let fling = thrown(3000.0);
        let first = fling.place(at(8.0)) / 0.008;
        assert!((first / 3000.0 - 1.0).abs() < 0.05, "{first}");
        let steps: Vec<f64> = (0..150)
            .map(|step| {
                let from = f64::from(step) * 8.333;
                fling.place(at(from + 8.333)) - fling.place(at(from))
            })
            .collect();
        assert!(steps.windows(2).all(|two| two[1] <= two[0] + 1e-6));
        // And it lands softly.
        assert!(steps[148] < 0.5);
    }

    #[test]
    fn what_hits_the_end_comes_back() {
        let fling = thrown(-3000.0);
        let bounce = Bounce::new(fling.speed(at(100.0)));
        assert!((-2800.0..-2300.0).contains(&bounce.speed), "{bounce:?}");
        assert_eq!(bounce.place(at(0.0)), 0.0);
        assert!(!bounce.is_over(at(0.0)) && !bounce.is_over(at(100.0)));
        assert!(bounce.place(at(41.0)) < -30.0);
        assert!(bounce.is_over(at(400.0)));
    }

    #[test]
    fn a_slow_finger_throws_nothing_and_none_goes_past_the_top_speed() {
        assert!(Fling::new(49.0).is_none());
        assert!(Fling::new(f64::NAN).is_none());
        let top = thrown(8000.0);
        let more = thrown(20_000.0);
        assert_eq!(top.place(at(100.0)), more.place(at(100.0)));
    }

    #[test]
    fn uneven_calls_make_even_pictures() {
        let mut beat = Beat::default();
        let late = [0.0, 2.0, 1.0, 3.0, 0.5, 2.5];
        let mut shown = Vec::new();
        for picture in 1..200_u32 {
            let call = f64::from(picture) * 8.333 + late[picture as usize % late.len()];
            shown.push(beat.next(at(call)).as_secs_f64() * 1000.0);
        }
        let steps: Vec<f64> = shown[50..].windows(2).map(|two| two[1] - two[0]).collect();
        assert!(
            steps.iter().all(|step| (step - 8.333).abs() < 0.6),
            "{steps:?}"
        );
    }

    #[test]
    fn it_goes_on_evenly_after_missed_pictures() {
        for gap in [25.0, 50.0, 300.0] {
            let mut beat = Beat::default();
            let mut now = 0.0;
            for _ in 0..20 {
                now += 8.333;
                beat.next(at(now));
            }
            now += gap;
            let mut shown = beat.next(at(now));
            assert!(shown.abs_diff(at(now)) < at(8.333), "{shown:?}");
            for _ in 0..10 {
                now += 8.333;
                let next = beat.next(at(now));
                let step = (next - shown).as_secs_f64() * 1000.0;
                assert!((step - 8.333).abs() < 1.5, "{gap}: {step}");
                shown = next;
            }
        }
    }

    #[test]
    fn it_follows_a_screen_that_changes_its_rate() {
        let mut beat = Beat::default();
        let mut now = 0.0;
        let mut shown = Duration::ZERO;
        let mut step = 0.0;
        for (pictures, pace) in [(20, 8.333), (60, 16.667), (60, 8.333)] {
            for _ in 0..pictures {
                now += pace;
                let next = beat.next(at(now));
                step = (next - shown).as_secs_f64() * 1000.0;
                shown = next;
            }
            assert!((step - pace).abs() < 0.5, "{pace}: {step}");
            assert!(shown.abs_diff(at(now)) < at(pace));
        }
    }
}
