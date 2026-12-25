//! The history of the links between segments, so a rule can see `prevSegments` and `nextSegments` as they stood
//! when an event fired, not only as the finished graph holds them.
use super::segments::SegmentId;

#[derive(Clone, Copy)]
pub struct Link {
    segment: SegmentId,
    added: u32,
    removed: u32,
}

impl Link {
    pub fn at(segment: SegmentId, added: u32) -> Link {
        Link {
            segment,
            added,
            removed: u32::MAX,
        }
    }
}

/// The links of a log that stood at `at`.
pub fn standing(log: &[Link], at: u32) -> Vec<SegmentId> {
    log.iter()
        .filter(|link| link.added <= at && at < link.removed)
        .map(|link| link.segment)
        .collect()
}

/// `remove` on a list whose links are logged: the link removed is marked removed at `clock`.
pub fn unlink(list: &mut Vec<SegmentId>, log: &mut [Link], value: SegmentId, clock: u32) {
    let Some(last) = list.len().checked_sub(1) else { return };
    let at = list.iter().position(|held| *held == value).unwrap_or(last);
    if let Some(link) = log.iter_mut().filter(|link| link.removed == u32::MAX).nth(at) {
        link.removed = clock;
    }
    list.remove(at);
}
