//! Pure, delta-driven timelines. Supply elapsed time from App::advance or a test clock.
//! One key names one property. Different keys run in parallel. Values are sampled
//! before painting, so repeated damage passes do not change time.
use crate::{Point, Rect};
pub use simple_easing as ease;
use std::time::Duration;

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn position(a: Point, b: Point, t: f32) -> Point {
    Point {
        x: mix(a.x, b.x, t),
        y: mix(a.y, b.y, t),
    }
}
pub fn color(a: u32, b: u32, t: f32) -> u32 {
    let channel = |s: u32| {
        mix(((a >> s) & 255) as f32, ((b >> s) & 255) as f32, t)
            .round()
            .clamp(0., 255.) as u32
    };
    channel(16) << 16 | channel(8) << 8 | channel(0)
}
/// Translation, uniform scale and rotation (radians) around a local origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub offset: Point,
    pub scale: f32,
    pub angle: f32,
    pub opacity: f32,
}
impl Default for Transform {
    fn default() -> Self {
        Self {
            offset: Point::default(),
            scale: 1.,
            angle: 0.,
            opacity: 1.,
        }
    }
}
impl Transform {
    pub fn between(self, b: Self, t: f32) -> Self {
        Self {
            offset: position(self.offset, b.offset, t),
            scale: mix(self.scale, b.scale, t),
            angle: mix(self.angle, b.angle, t),
            opacity: mix(self.opacity, b.opacity, t).clamp(0., 1.),
        }
    }
    pub fn map(self, p: Point) -> Point {
        let (s, c) = self.angle.sin_cos();
        Point {
            x: self.offset.x + self.scale * (p.x * c - p.y * s),
            y: self.offset.y + self.scale * (p.y * c + p.x * s),
        }
    }
    pub fn unmap(self, p: Point) -> Option<Point> {
        if self.scale.abs() < f32::EPSILON {
            return None;
        }
        let (s, c) = self.angle.sin_cos();
        let x = p.x - self.offset.x;
        let y = p.y - self.offset.y;
        Some(Point {
            x: (x * c + y * s) / self.scale,
            y: (y * c - x * s) / self.scale,
        })
    }
}
pub fn damage(a: Rect, b: Rect) -> Rect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    Rect::new(
        x,
        y,
        (a.x + a.w).max(b.x + b.w) - x,
        (a.y + a.h).max(b.y + b.h) - y,
    )
}

#[derive(Clone, Copy, Debug)]
pub enum Curve {
    Ease(fn(f32) -> f32),
    /// Underdamped oscillator. Duration is a hard stop for the settling tail.
    Spring {
        frequency_hz: f32,
        damping_ratio: f32,
    },
}
#[derive(Clone, Copy, Debug)]
pub struct Transition {
    pub duration: Duration,
    pub delay: Duration,
    pub curve: Curve,
}
impl Transition {
    pub const fn ease(ms: u64, curve: fn(f32) -> f32) -> Self {
        Self {
            duration: Duration::from_millis(ms),
            delay: Duration::ZERO,
            curve: Curve::Ease(curve),
        }
    }
    pub const fn spring(hz: f32, damping: f32) -> Self {
        Self {
            duration: Duration::from_millis(1200),
            delay: Duration::ZERO,
            curve: Curve::Spring {
                frequency_hz: hz,
                damping_ratio: damping,
            },
        }
    }
    pub const fn delayed(mut self, ms: u64) -> Self {
        self.delay = Duration::from_millis(ms);
        self
    }
    pub const fn to(self, target: f32) -> Keyframe {
        Keyframe {
            transition: self,
            target,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Keyframe {
    pub transition: Transition,
    pub target: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);
#[derive(Clone, Copy, Debug)]
pub struct Sample<K> {
    pub key: K,
    pub ticket: Ticket,
    pub value: f32,
    pub velocity: f32,
    pub finished: bool,
}
struct Track<K> {
    sample: Sample<K>,
    origin: f32,
    initial_velocity: f32,
    age: Duration,
    step: Keyframe,
    remaining: std::vec::IntoIter<Keyframe>,
}
impl<K: Copy> Track<K> {
    fn step(&mut self, dt: Duration, reduce: bool) -> Sample<K> {
        self.age = self.age.saturating_add(dt);
        loop {
            let Keyframe {
                transition: tr,
                target,
            } = self.step;
            let Some(t) = self
                .age
                .checked_sub(tr.delay)
                .or_else(|| reduce.then_some(Duration::ZERO))
            else {
                return self.sample;
            };
            let mut complete = reduce || t >= tr.duration;
            if !complete {
                let seconds = t.as_secs_f32();
                match tr.curve {
                    Curve::Ease(f) => {
                        let length = tr.duration.as_secs_f32();
                        let x = seconds / length;
                        let left = (x - 0.0005).max(0.);
                        let right = (x + 0.0005).min(1.);
                        self.sample.value = mix(self.origin, target, f(x));
                        self.sample.velocity = (target - self.origin) * (f(right) - f(left))
                            / ((right - left) * length)
                    }
                    Curve::Spring {
                        frequency_hz,
                        damping_ratio,
                    } => {
                        // Closed form, including the velocity inherited on re-target.
                        let w = frequency_hz.clamp(0.1, 100.) * std::f32::consts::TAU;
                        let decay = w * damping_ratio.clamp(0.01, 0.999);
                        let wd = (w * w - decay * decay).sqrt();
                        let a = self.origin - target;
                        let b = (self.initial_velocity + decay * a) / wd;
                        let (s, c) = (wd * seconds).sin_cos();
                        let envelope = (-decay * seconds).exp();
                        let offset = envelope * (a * c + b * s);
                        self.sample.value = target + offset;
                        self.sample.velocity = envelope * wd * (b * c - a * s) - decay * offset;
                        complete = self.remaining.len() == 0
                            && offset.abs() < 0.0001
                            && self.sample.velocity.abs() < 0.001;
                    }
                }
            }
            if !complete {
                return self.sample;
            }
            self.sample.value = target;
            self.sample.velocity = 0.;
            if let Some(step) = self.remaining.next() {
                self.step = step;
                self.age = t.saturating_sub(tr.duration);
                self.origin = target;
                self.initial_velocity = 0.;
            } else {
                self.sample.finished = true;
                return self.sample;
            }
        }
    }
}
pub struct Timeline<K> {
    active: Vec<Track<K>>,
    serial: u64,
}
impl<K> Default for Timeline<K> {
    fn default() -> Self {
        Self {
            active: Vec::new(),
            serial: 0,
        }
    }
}
impl<K: Copy + Eq> Timeline<K> {
    pub fn len(&self) -> usize {
        self.active.len()
    }
    pub fn is_empty(&self) -> bool {
        self.active.is_empty()
    }
    pub fn sample(&self, key: K) -> Option<Sample<K>> {
        self.active
            .iter()
            .find(|t| t.sample.key == key)
            .map(|t| t.sample)
    }
    pub fn cancel(&mut self, ticket: Ticket) -> bool {
        let Some(i) = self.active.iter().position(|t| t.sample.ticket == ticket) else {
            return false;
        };
        self.active.swap_remove(i);
        true
    }
    pub fn stop(&mut self, key: K) -> Option<f32> {
        let sample = self.sample(key)?;
        self.cancel(sample.ticket);
        Some(sample.value)
    }
    pub fn start(&mut self, key: K, from: f32, step: Keyframe) -> Ticket {
        self.sequence(key, from, step, [])
    }
    /// Reuse the last presented value and velocity if the property is already moving.
    pub fn sequence(
        &mut self,
        key: K,
        from: f32,
        first: Keyframe,
        rest: impl IntoIterator<Item = Keyframe>,
    ) -> Ticket {
        let old = self.sample(key);
        let origin = old.map_or(from, |v| v.value);
        let initial_velocity = old.map_or(0., |v| v.velocity);
        if let Some(v) = old {
            self.cancel(v.ticket);
        }
        self.serial = self.serial.checked_add(1).expect("ticket space exhausted");
        let ticket = Ticket(self.serial);
        self.active.push(Track {
            sample: Sample {
                key,
                ticket,
                value: origin,
                velocity: initial_velocity,
                finished: false,
            },
            origin,
            initial_velocity,
            age: Duration::ZERO,
            step: first,
            remaining: rest.into_iter().collect::<Vec<_>>().into_iter(),
        });
        ticket
    }
    /// Emits the final value once, then drops that track. No work for empty timelines.
    pub fn advance(&mut self, delta: Duration, reduced: bool, mut emit: impl FnMut(Sample<K>)) {
        self.active.retain_mut(|t| {
            let s = t.step(delta, reduced);
            emit(s);
            !s.finished
        });
    }
    pub fn trim(&mut self) {
        self.active.shrink_to_fit()
    }
}
