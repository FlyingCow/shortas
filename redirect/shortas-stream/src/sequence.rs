//! Finds offsets a Fluvio stream skipped.

use std::ops::Range;

/// Finds offsets the stream skipped. The stream skips the first record of a
/// fetch that follows a full one (about every megabyte, so mostly when reading
/// a backlog), and offsets of a partition have no gaps otherwise.
#[derive(Debug, Default)]
pub struct Sequence {
    next: Option<i64>,
}

impl Sequence {
    /// Notes that `offset` was read. Returns the offsets skipped before it.
    pub fn read(&mut self, offset: i64) -> Range<i64> {
        let skipped = match self.next {
            Some(next) if offset > next => next..offset,
            _ => offset..offset,
        };
        self.next = Some(self.next.map_or(offset + 1, |next| next.max(offset + 1)));
        skipped
    }
}

#[cfg(test)]
mod tests {
    use super::Sequence;

    #[test]
    fn finds_skipped_offsets() {
        let mut sequence = Sequence::default();
        let read: Vec<_> = [40, 41, 43, 44, 48, 49].iter().map(|&o| sequence.read(o)).collect();
        assert_eq!(read, [40..40, 41..41, 42..43, 44..44, 45..48, 49..49]);
    }

    #[test]
    fn the_first_offset_and_repeats_skip_nothing() {
        let mut sequence = Sequence::default();
        assert!(sequence.read(1_000).is_empty());
        // Records read again, such as after reconnecting, are not gaps.
        assert!(sequence.read(998).is_empty());
        assert!(sequence.read(1_001).is_empty());
        assert_eq!(sequence.read(1_003), 1_002..1_003);
    }
}
