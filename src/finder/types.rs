
/// Per-state aliases used across finder modules.
pub type PerState = (Vec<(usize, String)>, Vec<BFSState>);
pub type PerStateVec = Vec<PerState>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PositionState {
    /// No attempt has been made to match this word yet for the current key.
    Unexplored,
    /// The word has a match and the usize is the index of the last matched character.
    Matched(usize),
    /// The word was considered but no match could be found for the current key;
    /// it will not match for further extensions of the same key.
    Exhausted,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BFSState {
    /// The current key (subsequence) built so far.
    pub key: String,
    /// Per-word detailed position state.
    pub positions: Vec<PositionState>,
    /// Number of words currently Matched(_) in this state (kept for O(1) checks).
    pub matched_count: usize,
}
