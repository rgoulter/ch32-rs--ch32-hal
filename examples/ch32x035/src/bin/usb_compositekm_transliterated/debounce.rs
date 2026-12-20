//! Debounce one key. The first different sample starts the count at zero.
fn sample(stable: bool, previous: bool, raw: bool, count: u8) -> (u8, bool) {
    if raw == stable || raw != previous {
        return (0, false);
    }
    let count = count + 1;
    (count, count >= 5)
}

#[derive(Clone, Copy)]
struct KeyState {
    stable: bool,
    previous: bool,
    count: u8,
}

pub struct MatrixDebouncer<const N: usize> {
    keys: [KeyState; N],
}

impl<const N: usize> MatrixDebouncer<N> {
    pub const fn new() -> Self {
        Self {
            keys: [KeyState { stable: false, previous: false, count: 0 }; N],
        }
    }

    pub fn update(&mut self, frame: &[bool; N], mut emit: impl FnMut(usize, bool)) {
        for (index, (key, &raw)) in self.keys.iter_mut().zip(frame).enumerate() {
            let (count, changed) = sample(key.stable, key.previous, raw, key.count);
            key.count = count;
            if changed {
                emit(index, raw);
                key.stable = raw;
            }
            key.previous = raw;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::sample;

    #[test]
    fn press_and_release_require_six_consecutive_samples() {
        for raw in [true, false] {
            let stable = !raw;
            let mut result = sample(stable, stable, raw, 0);
            assert_eq!(result, (0, false));
            for expected in 1..5 {
                result = sample(stable, raw, raw, result.0);
                assert_eq!(result, (expected, false));
            }
            assert_eq!(sample(stable, raw, raw, result.0), (5, true));
            assert_eq!(sample(raw, raw, raw, 5), (0, false));
        }
    }

    #[test]
    fn bounce_before_the_threshold_restarts_the_count() {
        assert_eq!(sample(false, true, false, 4), (0, false));
        assert_eq!(sample(false, false, true, 0), (0, false));
    }

    #[test]
    fn simultaneous_keys_emit_in_index_order_while_a_bouncing_key_settles() {
        let mut matrix = super::MatrixDebouncer::new();
        let mut events = Vec::new();
        for tick in 0..16 {
            let frame = [tick < 8, (2..9).contains(&tick) && tick != 3, tick < 8];
            matrix.update(&frame, |i, pressed| events.push((tick, i, pressed)));
        }
        assert_eq!(events, [(5, 0, true), (5, 2, true), (13, 0, false), (13, 2, false)]);
    }
}
