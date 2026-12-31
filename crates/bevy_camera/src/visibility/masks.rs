// Store one bitmask per entity index. The generation guards against index reuse
// between culling and extraction. Clearing retains the allocation across frames.
#[derive(Default)]
pub(super) struct Masks(Vec<(u32, u32)>);

impl Masks {
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    pub(super) fn record(&mut self, index: usize, generation: u32, mask: u32) {
        if self.0.len() <= index {
            self.0.resize(index + 1, (0, 0));
        }
        self.0[index] = (generation, mask);
    }

    #[inline]
    pub(super) fn get(&self, index: usize, generation: u32) -> u32 {
        match self.0.get(index) {
            Some(&(current, mask)) if current == generation => mask,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recycled_indices_and_gaps_are_invisible() {
        let mut table = Masks::default();
        table.record(8191, 5, 1 << 31);
        table.record(4, 8, 3);
        assert_eq!(table.get(8191, 5), 1 << 31);
        assert_eq!(table.get(4, 9), 0);
        table.clear();
        table.record(8200, 1, 2);
        assert_eq!(table.get(8191, 5), 0);
        assert_eq!(table.get(4, 8), 0);
        assert_eq!(table.get(8201, 0), 0);
    }
}
