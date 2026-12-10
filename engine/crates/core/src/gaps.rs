//! Missing-byte ranges for a partial download.
//!
//! Ranges are half-open `[start, end)` and always kept sorted and merged.

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GapList {
    gaps: Vec<(u64, u64)>,
}

impl GapList {
    pub fn new() -> Self {
        Self { gaps: Vec::new() }
    }

    pub fn add(&mut self, start: u64, end: u64) {
        if start >= end {
            return;
        }

        let mut all = self.gaps.clone();
        all.push((start, end));
        all.sort_by_key(|range| range.0);

        let mut merged: Vec<(u64, u64)> = Vec::with_capacity(all.len());
        for (range_start, range_end) in all {
            if let Some(last) = merged.last_mut() {
                if range_start <= last.1 {
                    last.1 = last.1.max(range_end);
                    continue;
                }
            }
            merged.push((range_start, range_end));
        }
        self.gaps = merged;
    }

    /// Marks `[start, end)` as received.
    pub fn fill(&mut self, start: u64, end: u64) {
        if start >= end {
            return;
        }

        let mut remaining = Vec::new();
        for &(gap_start, gap_end) in &self.gaps {
            if gap_end <= start || gap_start >= end {
                remaining.push((gap_start, gap_end));
                continue;
            }
            if gap_start < start {
                remaining.push((gap_start, start));
            }
            if gap_end > end {
                remaining.push((end, gap_end));
            }
        }
        self.gaps = remaining;
    }

    pub fn intersects(&self, start: u64, end: u64) -> bool {
        self.gaps
            .iter()
            .any(|&(gap_start, gap_end)| gap_start < end && gap_end > start)
    }

    pub fn contains(&self, position: u64) -> bool {
        self.gaps
            .iter()
            .any(|&(start, end)| position >= start && position < end)
    }

    pub fn covered_bytes(&self) -> u64 {
        self.gaps.iter().map(|&(start, end)| end - start).sum()
    }

    pub fn ranges(&self) -> &[(u64, u64)] {
        &self.gaps
    }

    pub fn len(&self) -> usize {
        self.gaps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.gaps.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_overlapping_ranges() {
        let mut gaps = GapList::new();
        gaps.add(10, 20);
        gaps.add(15, 30);
        gaps.add(40, 50);
        gaps.add(30, 40);
        assert_eq!(gaps.ranges(), &[(10, 50)]);
        assert_eq!(gaps.covered_bytes(), 40);
    }

    #[test]
    fn fill_splits_and_removes() {
        let mut gaps = GapList::new();
        gaps.add(0, 100);
        gaps.fill(10, 20);
        assert_eq!(gaps.ranges(), &[(0, 10), (20, 100)]);
        gaps.fill(0, 10);
        assert_eq!(gaps.ranges(), &[(20, 100)]);
        gaps.fill(20, 100);
        assert!(gaps.is_empty());
    }

    #[test]
    fn intersections() {
        let mut gaps = GapList::new();
        gaps.add(100, 200);
        assert!(gaps.intersects(150, 160));
        assert!(gaps.intersects(50, 150));
        assert!(!gaps.intersects(0, 100));
        assert!(gaps.contains(100));
        assert!(!gaps.contains(200));
    }
}
