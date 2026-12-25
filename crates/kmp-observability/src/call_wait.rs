/// Something a call waits on that is not its own work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallWait {
    /// The judge's answer, or the deadline it did not meet.
    Judgement,
    /// The store's write lock, held by another writer.
    StoreLock,
    /// The store's commit, which returns once the disk has the write.
    StoreCommit,
}

impl CallWait {
    /// How many kinds there are.
    pub(crate) const COUNT: usize = 3;
}
