//! Where one call of a run sits, and the id it goes by.

#[cfg(test)]
mod tests;

/// How many numbers a run call's id holds after its `r`: run, position, round and seq.
const ID_PARTS: usize = 4;

/// Where one call of a run sits: its step, the round of that step, and its place in the round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallAt {
    /// The run's number.
    pub run: u64,
    /// The step's position in the run.
    pub position: usize,
    /// The round of the step's conversation, counting from 0.
    pub round: usize,
    /// The call's place in its round, counting from 0.
    pub seq: usize,
}

impl CallAt {
    /// The call's id, such as `r7-0-1-0`: unique on this machine, since run numbers never
    /// repeat, and the same after a restart.
    #[must_use]
    pub fn id(self) -> String {
        format!("r{}-{}-{}-{}", self.run, self.position, self.round, self.seq)
    }

    /// Where the call `id` names sits, the reverse of [`Self::id`], or `None` when `id` isn't
    /// a run call's id exactly as [`Self::id`] writes it.
    #[must_use]
    pub fn parse(id: &str) -> Option<Self> {
        let mut parts = id.strip_prefix('r')?.splitn(ID_PARTS, '-');
        let run = parts.next()?.parse().ok()?;
        let mut next = || parts.next()?.parse().ok();
        let at = Self { run, position: next()?, round: next()?, seq: next()? };
        (at.id() == id).then_some(at)
    }
}
