//! Interruptible easing: a new target starts from wherever the value is now.

use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub struct Anim {
    from: f32,
    to: f32,
    start: Instant,
    length: Duration,
}

impl Anim {
    pub fn new(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            start: Instant::now(),
            length: Duration::ZERO,
        }
    }

    pub fn target(&self) -> f32 {
        self.to
    }

    pub fn value(&self) -> f32 {
        if self.length.is_zero() {
            return self.to;
        }
        let t = self.start.elapsed().as_secs_f32() / self.length.as_secs_f32();
        self.from + (self.to - self.from) * ease_out(t)
    }

    pub fn moving(&self) -> bool {
        self.start.elapsed() < self.length
    }

    pub fn jump(&mut self, value: f32) {
        *self = Self::new(value);
    }

    pub fn go(&mut self, to: f32, ms: u64) {
        if (to - self.to).abs() < 0.01 {
            return;
        }
        self.from = self.value();
        self.to = to;
        self.start = Instant::now();
        self.length = Duration::from_millis(if animations_on() { ms } else { 0 });
    }
}

/// cubic-bezier(.22, 1, .36, 1), by bisection on x.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 || t >= 1.0 {
        return t;
    }
    let curve = |a: f32, b: f32, s: f32| {
        let r = 1.0 - s;
        3.0 * r * r * s * a + 3.0 * r * s * s * b + s * s * s
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..14 {
        let mid = (low + high) / 2.0;
        if curve(0.22, 0.36, mid) < t {
            low = mid;
        } else {
            high = mid;
        }
    }
    curve(1.0, 1.0, (low + high) / 2.0)
}

/// Windows' "Animation effects" switch.
pub fn animations_on() -> bool {
    use std::sync::atomic::{AtomicU8, Ordering};
    static CACHED: AtomicU8 = AtomicU8::new(2);
    static READ: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
    let mut read = READ.lock().unwrap_or_else(|e| e.into_inner());
    if read.is_none_or(|at| at.elapsed() > Duration::from_secs(5)) {
        use windows::Win32::UI::WindowsAndMessaging::{
            SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
        };
        let mut on = windows::core::BOOL(1);
        let _ = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some(&mut on as *mut _ as *mut _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        };
        CACHED.store(on.as_bool() as u8, Ordering::Relaxed);
        *read = Some(Instant::now());
    }
    CACHED.load(Ordering::Relaxed) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_is_monotonic_and_ends_at_one() {
        let mut last = 0.0;
        for i in 0..=100 {
            let v = ease_out(i as f32 / 100.0);
            assert!(v + 1e-3 >= last, "{i}: {v} < {last}");
            last = v;
        }
        assert_eq!(last, 1.0);
    }

    #[test]
    fn retarget_keeps_the_current_value() {
        let mut a = Anim::new(10.0);
        a.go(20.0, 10_000);
        let before = a.value();
        a.go(0.0, 10_000);
        assert!((a.value() - before).abs() < 0.5);
    }
}
