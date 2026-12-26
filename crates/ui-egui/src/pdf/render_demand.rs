//! Bounded, latest-only demand for rasters of the already accepted PDF.
//! Tickets authorize rendering/cache insertion, never PDF or source authority.

use std::{cmp::Ordering, sync::Arc};

const MAX_DEMAND: usize = 32;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(super) struct Key {
    pub generation: u64,
    pub page: usize,
    pub scale_milli: u32,
    pub thumbnail: bool,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Priority {
    Primary,
    Visible,
    Fringe,
    Thumbnail,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Candidate {
    pub key: Key,
    pub cap: usize,
    pub priority: Priority,
    pub distance: f32,
}

impl Candidate {
    fn order(&self, other: &Self) -> Ordering {
        self.priority.cmp(&other.priority).then_with(|| self.distance.total_cmp(&other.distance)).then_with(|| self.key.cmp(&other.key))
    }
}

/// The actual frame may contain arbitrarily many tiny visible pages. Keep
/// only the best bounded metadata, including existing cached visible keys.
pub(super) fn offer(candidates: &mut Vec<Candidate>, candidate: Candidate, max_pages: usize) {
    if let Some(previous) = candidates.iter_mut().find(|previous| previous.key == candidate.key) {
        let cap = previous.cap.min(candidate.cap);
        if candidate.order(previous).is_lt() {
            *previous = candidate;
        }
        previous.cap = cap;
    } else {
        candidates.push(candidate);
    }
    candidates.sort_by(Candidate::order);
    let mut pages = 0usize;
    candidates.retain(|candidate| {
        if candidate.key.thumbnail {
            return true;
        }
        pages += 1;
        pages <= max_pages
    });
    candidates.truncate(MAX_DEMAND);
}

#[derive(Debug)]
pub(super) struct Ticket {
    pub key: Key,
    pub cap: usize,
}

enum State {
    Queued,
    Rendering,
    Failed(String),
}

struct Entry {
    ticket: Arc<Ticket>,
    state: State,
}

#[derive(Default)]
pub(super) struct Demand {
    entries: Vec<Entry>,
    // Real worker activity is distinct from the wanted entries: revocation
    // must not forget an obsolete call which can still report a fatal error.
    active: Option<Arc<Ticket>>,
    fatal: Option<(u64, String)>,
    fatal_notice: bool,
}

impl Demand {
    /// A stable wanted key retains its exact ticket, even across re-ranking.
    /// Removing/reintroducing the same key creates a distinct allocation.
    pub fn replace(&mut self, missing: &[Candidate]) {
        let fatal = self.fatal.as_ref().map(|(generation, _)| *generation);
        self.entries.retain(|entry| {
            missing
                .iter()
                .take(MAX_DEMAND)
                .any(|candidate| Some(candidate.key.generation) != fatal && entry.ticket.key == candidate.key && entry.ticket.cap == candidate.cap)
        });
        for (index, candidate) in missing.iter().take(MAX_DEMAND).filter(|candidate| Some(candidate.key.generation) != fatal).enumerate() {
            let position = self.entries.iter().position(|entry| entry.ticket.key == candidate.key && entry.ticket.cap == candidate.cap);
            let position = position.unwrap_or_else(|| {
                self.entries.push(Entry { ticket: Arc::new(Ticket { key: candidate.key, cap: candidate.cap }), state: State::Queued });
                self.entries.len() - 1
            });
            self.entries.swap(index, position);
        }
    }

    pub fn take_next(&mut self, generation: u64) -> Option<Arc<Ticket>> {
        if self.active.is_some() {
            return None;
        }
        let entry = self.entries.iter_mut().find(|entry| entry.ticket.key.generation == generation && matches!(entry.state, State::Queued))?;
        entry.state = State::Rendering;
        let ticket = entry.ticket.clone();
        self.active = Some(ticket.clone());
        Some(ticket)
    }

    pub fn finish_active(&mut self, ticket: &Arc<Ticket>) {
        if self.active.as_ref().is_some_and(|active| Arc::ptr_eq(active, ticket)) {
            self.active = None;
        }
    }

    pub fn active_for(&self, generation: u64) -> bool {
        self.active.as_ref().is_some_and(|ticket| ticket.key.generation == generation)
    }

    pub fn rendering(&self, ticket: &Arc<Ticket>) -> bool {
        self.entries.iter().any(|entry| Arc::ptr_eq(&entry.ticket, ticket) && matches!(entry.state, State::Rendering))
    }

    pub fn complete(&mut self, ticket: &Arc<Ticket>) -> bool {
        let Some(index) = self.entries.iter().position(|entry| Arc::ptr_eq(&entry.ticket, ticket) && matches!(entry.state, State::Rendering)) else {
            return false;
        };
        self.entries.remove(index);
        true
    }

    pub fn fail(&mut self, ticket: &Arc<Ticket>, error: String) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| Arc::ptr_eq(&entry.ticket, ticket) && matches!(entry.state, State::Rendering)) {
            entry.state = State::Failed(error);
        }
    }

    pub fn failure(&self, key: Key, cap: usize) -> Option<&str> {
        self.entries.iter().find_map(|entry| match &entry.state {
            State::Failed(error) if entry.ticket.key == key && entry.ticket.cap <= cap => Some(error.as_str()),
            _ => None,
        })
    }

    /// A backend panic invalidates the accepted decoder, irrespective of
    /// whether the particular raster ticket is still wanted. Only a newly
    /// accepted document (or clear) resets this retirement.
    pub fn retire_generation(&mut self, generation: u64, error: String) {
        self.entries.retain(|entry| entry.ticket.key.generation != generation);
        if self.fatal_error(generation).is_none() {
            self.fatal = Some((generation, error));
            self.fatal_notice = false;
        }
    }

    /// One wake for current decoder retirement, whether a normal result
    /// drain or the frame's final demand commit sees it first.
    pub fn take_fatal_notice(&mut self, generation: u64) -> bool {
        if self.fatal_notice || self.fatal_error(generation).is_none() {
            return false;
        }
        self.fatal_notice = true;
        true
    }

    pub fn fatal_error(&self, generation: u64) -> Option<&str> {
        self.fatal.as_ref().filter(|(current, _)| *current == generation).map(|(_, error)| error.as_str())
    }

    pub fn revoke(&mut self) {
        self.entries.clear();
    }

    pub fn revoke_pages(&mut self) {
        self.entries.retain(|entry| entry.ticket.key.thumbnail);
    }

    pub fn reset(&mut self) {
        self.revoke();
        self.fatal = None;
        self.fatal_notice = false;
        // Only the worker's guard ends an actual active call.
    }

    pub fn pending(&self) -> bool {
        self.entries.iter().any(|entry| !matches!(entry.state, State::Failed(_)))
    }

    #[cfg(test)]
    pub fn any_failure(&self) -> bool {
        self.entries.iter().any(|entry| matches!(entry.state, State::Failed(_)))
    }

    #[cfg(test)]
    pub fn tickets(&self) -> Vec<Arc<Ticket>> {
        self.entries.iter().map(|entry| entry.ticket.clone()).collect()
    }
}
