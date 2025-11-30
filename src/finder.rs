use rayon::prelude::*;
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AbbrevFinder {
    words: Vec<String>,

    /// Precomputed lookup tables for each word.
    ///
    /// Structure:
    ///
    /// - `position_maps[i]` corresponds to the i-th word in `words`.
    /// - `position_maps[i][pos]` is a `HashMap<char, usize>` mapping a character `c`
    ///   to the first index at or after `pos` where `c` appears in `words[i]`.
    /// - Each per-word vector has `words[i].len() + 1` entries; the final map (at
    ///   index `words[i].len()`) is empty and indicates there are no further
    ///   characters to match.
    ///
    /// Example: for the word "abca" (`len = 4`), `position_maps[i]` has 5 maps:
    /// - index 0: maps characters to their first occurrence at or after 0
    /// - index 1: maps characters to their first occurrence at or after 1
    /// - index 2: ...
    /// - index 4: empty map (no positions >= 4)
    ///
    /// These tables let the algorithm quickly determine, given a current match
    /// position `pos`, where the next character can be found without scanning
    /// the word string repeatedly.
    position_maps: Vec<Vec<HashMap<char, usize>>>,

    /// Per-position cached unique character lists.
    ///
    /// - `position_chars[i][pos]` is a Vec<char> of the distinct characters that
    ///   appear at or after `pos` in `words[i]`. This is computed once at
    ///   construction time to avoid iterating HashMap keys repeatedly during BFS.
    /// - Each per-word vector has `words[i].len() + 1` entries; the final entry
    ///   is empty.
    ///
    /// Having this cache lets `next_chars` iterate precomputed small vectors
    /// rather than traversing and cloning HashMap keys repeatedly.
    position_chars: Vec<Vec<Vec<char>>>,

    /// Precomputed indices of words that are a subsequence of some other word.
    ///
    /// This is computed once in `new()` because the result is deterministic and
    /// does not change for the lifetime of the finder. It mirrors what the old
    /// `find_subsequence` computed on demand.
    subsequence_indices: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum PositionState {
    /// No attempt has been made to match this word yet for the current key.
    Unexplored,
    /// The word has a match and the usize is the index of the last matched character.
    Matched(usize),
    /// The word was considered but no match could be found for the current key;
    /// it will not match for further extensions of the same key.
    Exhausted,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct BFSState {
    /// The current key (subsequence) built so far.
    key: String,
    /// Per-word detailed position state.
    positions: Vec<PositionState>,
    /// Number of words currently in Matched(_) state for this BFSState.
    /// Maintained to allow O(1) checks for uniqueness instead of scanning
    /// `positions` repeatedly.
    matched_count: usize,
}

impl AbbrevFinder {
    /// Builds lookup tables for all words to find next character spots.
    ///
    /// Arguments:
    ///
    /// - `words`: The words that require indexing.
    ///
    /// Returns:
    ///
    /// - [`Vec<Vec<HashMap<char, usize>>>`]: `result[i][pos][c]` gives the first index
    ///   at or after `pos` where `c` appears in `words[i]`. Each word contributes
    ///   `words[i].len() + 1` entries and the final map is empty.
    fn build_position_maps(words: &[&str]) -> Vec<Vec<HashMap<char, usize>>> {
        let mut tables = Vec::with_capacity(words.len());
        for word in words {
            let chars: Vec<char> = word.chars().collect();
            let mut table = Vec::with_capacity(chars.len() + 1);
            let mut next = HashMap::new();
            table.push(HashMap::new());
            for idx in (0..chars.len()).rev() {
                let _ = next.insert(chars[idx], idx);
                table.push(next.clone());
            }
            table.reverse();
            tables.push(table);
        }
        tables
    }

    /// Build per-position unique character vectors to accelerate `next_chars`.
    ///
    /// For each word and for each position `pos` this creates a Vec<char> of the
    /// distinct characters that appear at or after `pos`. The vectors are kept
    /// in stable (sorted) order to make iteration deterministic.
    fn build_position_chars_from_maps(maps: &[Vec<HashMap<char, usize>>]) -> Vec<Vec<Vec<char>>> {
        let mut tables: Vec<Vec<Vec<char>>> = Vec::with_capacity(maps.len());
        for per_word_maps in maps {
            let mut table: Vec<Vec<char>> = Vec::with_capacity(per_word_maps.len());
            // For each position map, collect its keys, sort for determinism.
            for map in per_word_maps.iter() {
                let mut v: Vec<char> = map.keys().cloned().collect();
                v.sort_unstable();
                table.push(v);
            }
            tables.push(table);
        }
        tables
    }

    /// Constructs the BFS seed state with an empty key and all words unexplored.
    ///
    /// Returns:
    ///
    /// - [`BFSState`]: A state where every word is `PositionState::Unexplored` and the key is empty.
    fn build_initial_state(&self) -> BFSState {
        let positions = vec![PositionState::Unexplored; self.words.len()];
        BFSState {
            key: String::new(),
            positions,
            matched_count: 0,
        }
    }

    /// Find indices of words that are a subsequence of at least one other word
    /// in the collection. This uses only the precomputed `position_maps` via
    /// `occurrence_vector_for` and does not inspect raw word strings.
    ///
    /// Returns:
    /// - [`Vec<usize>`]: indices i such that there exists j != i where
    /// words[i] is a subsequence of words[j].
    fn init_find_subsequence(&self) -> Vec<usize> {
        let mut res: Vec<usize> = Vec::new();
        let n = self.words.len();
        for i in 0..n {
            for j in 0..n {
                if i == j {
                    continue;
                }
                // occurrence_vector_for returns empty vec on non-match.
                let occ = self.occurrence_vector_for(j, &self.words[i]);
                if !occ.is_empty() {
                    res.push(i);
                    break;
                }
            }
        }
        res
    }

    /// Creates an `AbbrevFinder` backed by cloned words and their lookup maps.
    ///
    /// Arguments:
    ///
    /// - `words`: The words that should be abbreviated.
    fn new(words: &[&str]) -> Self {
        let cloned: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        let position_maps = Self::build_position_maps(words);
        let position_chars = Self::build_position_chars_from_maps(&position_maps);
        let mut result = Self {
            words: cloned,
            position_maps,
            position_chars,
            subsequence_indices: Vec::new(),
        };
        result.subsequence_indices = result.init_find_subsequence();
        result
    }

    /// Returns the next BFS state when extending `current` with `next_char`.
    ///
    /// Arguments:
    ///
    /// - `current`: State describing the current subsequence and matches.
    /// - `next_char`: Candidate character to append.
    ///
    /// Returns:
    ///
    /// - [`BFSState`]: A new state covering the extended subsequence.
    fn extend_state_with_char(&self, current: &BFSState, next_char: char) -> BFSState {
        let (next_positions, matched_count) =
            self.compute_next_positions(&current.positions, next_char);
        let key = {
            let mut k = String::with_capacity(current.key.len() + 1);
            k.push_str(&current.key);
            k.push(next_char);
            k
        };
        BFSState {
            key,
            positions: next_positions,
            matched_count,
        }
    }

    /// Computes the positions of `next_char` for every word given the current match positions.
    ///
    /// Arguments:
    ///
    /// - `current_positions`: Slice of `PositionState` tracking the matching state per word.
    /// - `next_char`: The new character to search for.
    ///
    /// Returns:
    ///
    /// - [`Vec<PositionState>`]: Updated per-word states (`Matched(new_idx)` if found, otherwise `Exhausted`).
    fn compute_next_positions(
        &self,
        current_positions: &[PositionState],
        next_char: char,
    ) -> (Vec<PositionState>, usize) {
        // If any word is already Matched, we are in a "started" state and
        // Unexplored words must not begin matching in the middle of the key.
        let any_matched = current_positions
            .iter()
            .any(|p| matches!(p, PositionState::Matched(_)));

        let mut matched_count: usize = 0;

        let next_positions: Vec<PositionState> = current_positions
            .iter()
            .enumerate()
            .map(|(index, state)| {
                let res = match state {
                    PositionState::Matched(position) => {
                        let search_start = position + 1;
                        if search_start >= self.position_maps[index].len() {
                            PositionState::Exhausted
                        } else {
                            match self.position_maps[index][search_start].get(&next_char) {
                                Some(&new_pos) => PositionState::Matched(new_pos),
                                None => PositionState::Exhausted,
                            }
                        }
                    }
                    PositionState::Unexplored => {
                        if any_matched {
                            // Cannot start matching in the middle of the key.
                            PositionState::Exhausted
                        } else {
                            let search_start = 0;
                            if search_start >= self.position_maps[index].len() {
                                PositionState::Exhausted
                            } else {
                                match self.position_maps[index][search_start].get(&next_char) {
                                    Some(&new_pos) => PositionState::Matched(new_pos),
                                    None => PositionState::Exhausted,
                                }
                            }
                        }
                    }
                    PositionState::Exhausted => PositionState::Exhausted,
                };
                if matches!(res, PositionState::Matched(_)) {
                    matched_count += 1;
                }
                res
            })
            .collect();

        (next_positions, matched_count)
    }

    /// Determines whether exactly one word matches the given positions.
    ///
    /// Arguments:
    ///
    /// - `positions`: Current match positions for each word.
    ///
    /// Returns:
    ///
    /// - [`bool`]: `true` when a single word is matched, `false` otherwise.
    fn is_unique_match(&self, state: &BFSState) -> bool {
        state.matched_count == 1
    }

    /// Reconstructs the occurrence (index) vector for `key` within `word_index`.
    /// Uses the precomputed `position_maps` to deterministically find the sequence
    /// of match indices corresponding to the state's canonical matching process.
    ///
    /// Arguments:
    ///
    /// - `word_index`: Index of the word in `self.words` for which the occurrence
    ///   vector is desired.
    /// - `key`: The subsequence (candidate abbreviation) whose matched character
    ///   positions in the target word should be returned.
    ///
    /// Returns:
    ///
    /// - [`Vec<usize>`]: A vector of indices into `self.words[word_index]` indicating
    ///   where each character of `key` is matched (in order). If `key` does not
    ///   match the word (i.e. some character cannot be found following the
    ///   previous match), an empty vector is returned to signal "no match".
    fn occurrence_vector_for(&self, word_index: usize, key: &str) -> Vec<usize> {
        let mut vec = Vec::new();
        let mut search_start = 0;
        for ch in key.chars() {
            if search_start >= self.position_maps[word_index].len() {
                // No match possible; return empty vector to indicate non-match.
                return Vec::new();
            }
            match self.position_maps[word_index][search_start].get(&ch) {
                Some(&idx) => {
                    vec.push(idx);
                    search_start = idx + 1;
                }
                None => {
                    return Vec::new();
                }
            }
        }
        vec
    }

    /// Collects all characters that can extend the current BFS state.
    ///
    /// Arguments:
    ///
    /// - `positions`: The per-word positions defining the current state.
    ///
    /// Returns:
    ///
    /// - [`Vec<char>`]: Characters that can be used for the next BFS step.
    ///
    /// Implementation note:
    /// - Use SmallVec<[char; 16]> with linear duplicate check to avoid HashSet
    ///   allocations and hashing overhead while remaining Unicode-correct.
    fn next_chars(&self, positions: &[PositionState]) -> Vec<char> {
        // Use precomputed per-position character vectors to avoid iterating
        // HashMap keys and allocating per-call.
        //
        // We keep SmallVec for the final candidate list to prefer stack allocation
        // for the common small-branch case. Duplicates are avoided by a local
        // HashSet used only when the candidate count grows beyond the SmallVec
        // fast path; this keeps the common-case overhead low while remaining
        // correct for Unicode.
        let mut candidates: SmallVec<[char; 16]> = SmallVec::new();
        let mut need_set = false;
        let mut seen_set: HashSet<char> = HashSet::new();

        for (index, position) in positions.iter().enumerate() {
            let search_start = match position {
                PositionState::Matched(pos) => pos + 1,
                PositionState::Unexplored => 0,
                PositionState::Exhausted => continue,
            };
            if search_start >= self.position_chars[index].len() {
                continue;
            }
            for &ch in self.position_chars[index][search_start].iter() {
                if !need_set {
                    if !candidates.contains(&ch) {
                        candidates.push(ch);
                        if candidates.len() >= 16 {
                            // switch to HashSet to avoid O(n^2) behavior for many candidates
                            need_set = true;
                            for c in candidates.iter().cloned() {
                                let _ = seen_set.insert(c);
                            }
                        }
                    }
                } else {
                    if seen_set.insert(ch) {
                        candidates.push(ch);
                    }
                }
            }
        }

        candidates.into_iter().collect()
    }

    /// Helper: attempt to record a unique match from `state` into `results`.
    ///
    /// If the function detects that `state` uniquely matches a single word, it may
    /// update the corresponding entry in `results` for that word. The update
    /// follows these rules:
    /// - If `results[idx]` is `None`, the function stores `state.key`.
    /// - If `results[idx]` is `Some(existing)` and `state.key` is strictly shorter
    ///   than `existing`, the function replaces `existing` with `state.key`.
    /// - If `results[idx]` is `Some(existing)` and `state.key.len() == existing.len()`,
    ///   the function computes occurrence vectors for both keys via
    ///   [`self::occurrence_vector_for()`] and replaces `existing` only if the new
    ///   occurrence vector is lexicographically smaller.
    ///
    /// Arguments:
    ///
    /// - `state`: The BFSState that may uniquely identify a word.
    /// - `results`: Mutable reference to the per-word optional recorded keys.
    ///
    /// Returns:
    ///
    /// - [`bool`]: `true` if the function observed the state as a unique match.
    ///   The caller uses this to decide not to expand that state further.
    ///   The function will also return `true` if it updated `results`.
    fn record_if_unique_match(&self, state: &BFSState, results: &mut Vec<Option<String>>) -> bool {
        if !self.is_unique_match(state) {
            return false;
        }

        if let Some((idx, _)) = state
            .positions
            .iter()
            .enumerate()
            .find(|(_, pos)| matches!(pos, PositionState::Matched(_)))
        {
            let new_key = state.key.clone();
            let replace = match &results[idx] {
                Some(existing) => {
                    if new_key.len() < existing.len() {
                        true
                    } else if new_key.len() > existing.len() {
                        false
                    } else {
                        // same length -> compare occurrence vectors
                        let new_vec = self.occurrence_vector_for(idx, &new_key);
                        let existing_vec = self.occurrence_vector_for(idx, existing);
                        new_vec < existing_vec
                    }
                }
                None => true,
            };

            if replace {
                results[idx] = Some(new_key);
            }
        }
        true
    }

    /// Helper: push child BFS states (one per next character) into `queue`.
    ///
    /// Arguments:
    ///
    /// - `state`: Current BFS state to expand.
    /// - `queue`: Mutable BFS queue to push children into.
    ///
    /// Behavior:
    ///
    /// - Queries `next_chars` to obtain candidate characters.
    fn push_children(&self, state: &BFSState, queue: &mut VecDeque<BFSState>) {
        let chars = self.next_chars(&state.positions);
        for ch in chars {
            let next_state = self.extend_state_with_char(state, ch);
            queue.push_back(next_state);
        }
    }

    /// Handle a single BFS state popped from the queue.
    ///
    /// This function encapsulates the logic that was previously inlined inside
    /// `find`'s BFS loop. Given ownership of `state`, it will:
    ///
    /// - If `state` uniquely matches exactly one word, record the key into
    ///   `results` (using the existing tie-breaking rules) and not expand it.
    /// - Otherwise, attempt to prune the state when its key is strictly longer
    ///   than all already-recorded keys for the words it currently matches.
    /// - If the state is not pruned, expand it by pushing ordered children into `queue`.
    ///
    /// Arguments:
    ///
    /// - `state`: The BFSState that was popped from the BFS queue.
    /// - `results`: Mutable per-word optional recorded keys; may be updated.
    /// - `queue`: The BFS queue to push children into when expanding the state.
    fn handle_state(
        &self,
        state: BFSState,
        results: &mut Vec<Option<String>>,
        queue: &mut VecDeque<BFSState>,
    ) {
        // If the state uniquely matches exactly one word, record it and skip expansion.
        if self.record_if_unique_match(&state, results) {
            return;
        }

        // Prune states whose key is strictly longer than all recorded results for its matches.
        // Do not prune if any matched word lacks a recorded result or has equal length.
        let key_len = state.key.len();
        let matched_indices: Vec<usize> = state
            .positions
            .iter()
            .enumerate()
            .filter_map(|(i, p)| match p {
                PositionState::Matched(_) => Some(i),
                _ => None,
            })
            .collect();

        let can_prune = !matched_indices.is_empty()
            && matched_indices.iter().all(|&i| {
                results[i]
                    .as_ref()
                    .map_or(false, |existing| existing.len() < key_len)
            });

        if can_prune {
            // Skip expanding this state; move to next BFS candidate.
            return;
        }

        // Additional pruning:
        // Let `unmatched_indices` be the matched word indices that do NOT already
        // have a recorded result strictly shorter than the current key.
        // If every such index is known (via `find_subsequence`) to be a subsequence
        // of some other word, then this state cannot produce a shorter unique
        // abbreviation for any of them and can be pruned.
        let unmatched_indices: Vec<usize> = matched_indices
            .iter()
            .cloned()
            .filter(|&i| {
                // keep indices that do NOT have an existing strictly-shorter result
                !results[i]
                    .as_ref()
                    .map_or(false, |existing| existing.len() < key_len)
            })
            .collect();

        if !unmatched_indices.is_empty() {
            let subseqs = &self.subsequence_indices;
            if unmatched_indices.iter().all(|idx| subseqs.contains(idx)) {
                // All remaining candidates are known subsequences elsewhere;
                // prune this state.
                return;
            }
        }

        // Otherwise expand children in a deterministic, position-preference order.
        self.push_children(&state, queue);
    }

    /// TODO: streamline doc below (appended when this function is_emptychanged to be parallel)
    ///
    /// Finds the minimal unique abbreviation for each word in `words`.
    ///
    /// The algorithm returns, for each input word, a shortest subsequence (not
    /// necessarily contiguous) that uniquely identifies that word among the set.
    ///
    /// Important tie-break rule (position-preference):
    /// - When multiple subsequences of the same length uniquely identify a word,
    ///   prefer the subsequence whose vector of character-occurrence indices is
    ///   lexicographically smallest. Concretely, for a subsequence s the
    ///   occurrence-vector is the list of indices in the original word where each
    ///   character of s is matched (in increasing order). The vector comparison
    ///   uses standard lexicographic ordering.
    ///
    /// Example: For the word "abcd", consider candidates "bc" and "ad":
    /// - "bc" -> occurrence vector [1, 2]
    /// - "ad" -> occurrence vector [0, 3]
    /// Since [0, 3] < [1, 2] lexicographically, "ad" should be preferred.
    ///
    /// Arguments:
    ///
    /// - TODO:
    ///
    /// Returns:
    ///
    /// - TODO:
    ///
    /// Process a single BFS level in parallel and return the merged next-level states.
    ///
    /// This function runs the per-state work in parallel, then sequentially merges
    /// unique candidates into `results`, deduplicates and prunes children, and
    /// returns the deterministic next-level vector.
    /// Parallel per-state processing: produce (uniques, children) for each state.
    ///
    /// Returns a Vec where each entry corresponds to a cur_level state and contains:
    /// - Vec<(word_index, key)>: unique candidates discovered for that state
    /// - Vec<BFSState>: children states produced by extending the state
    fn per_state_work(&self, cur_level: &[BFSState]) -> Vec<(Vec<(usize, String)>, Vec<BFSState>)> {
        cur_level
            .par_iter()
            .map(|state| {
                if self.is_unique_match(state) {
                    if let Some((idx, _)) = state
                        .positions
                        .iter()
                        .enumerate()
                        .find(|(_, pos)| matches!(pos, PositionState::Matched(_)))
                    {
                        return (vec![(idx, state.key.clone())], Vec::new());
                    } else {
                        return (Vec::new(), Vec::new());
                    }
                }
                let next_chars = self.next_chars(&state.positions);
                let mut children = Vec::with_capacity(next_chars.len());
                for ch in next_chars {
                    children.push(self.extend_state_with_char(state, ch));
                }
                (Vec::new(), children)
            })
            .collect()
    }

    /// Sequentially merge unique candidates into `results` deterministically.
    ///
    /// Applies length and occurrence-vector tie-break rules.
    ///
    /// Arguments:
    ///
    /// - TODO:
    ///
    /// Returns:
    ///
    /// - TODO:
    fn merge_uniques(
        &self,
        per_state: &[(Vec<(usize, String)>, Vec<BFSState>)],
        results: &mut [Option<String>],
    ) {
        for (uniques, _) in per_state.iter() {
            for (idx, key) in uniques.iter() {
                let replace = match &results[*idx] {
                    Some(existing) => {
                        if key.len() < existing.len() {
                            true
                        } else if key.len() > existing.len() {
                            false
                        } else {
                            let new_vec = self.occurrence_vector_for(*idx, key);
                            let existing_vec = self.occurrence_vector_for(*idx, existing);
                            new_vec < existing_vec
                        }
                    }
                    None => true,
                };
                if replace {
                    results[*idx] = Some(key.clone());
                }
            }
        }
    }

    /// Collect children from per-state results, deduplicate by (key, positions),
    /// and return the resulting Vec<BFSState>.
    ///
    /// Arguments:
    ///
    /// - TODO:
    ///
    /// Returns:
    ///
    /// - TODO:
    fn collect_and_dedup_children(
        &self,
        per_state: Vec<(Vec<(usize, String)>, Vec<BFSState>)>,
    ) -> Vec<BFSState> {
        // Collect all children into a single vector.
        let mut next_level: Vec<BFSState> = per_state
            .into_iter()
            .flat_map(|(_, children)| children)
            .collect();

        // Fast path: nothing to do.
        if next_level.is_empty() {
            return next_level;
        }

        // Sort deterministically by (key length, key, positions).
        // Sorting allows us to perform deduplication by adjacency without hashing.
        next_level.sort_by(|a, b| {
            let len_cmp = a.key.len().cmp(&b.key.len());
            if len_cmp != std::cmp::Ordering::Equal {
                return len_cmp;
            }
            let key_cmp = a.key.cmp(&b.key);
            if key_cmp != std::cmp::Ordering::Equal {
                return key_cmp;
            }
            a.positions.cmp(&b.positions)
        });

        // Deduplicate adjacent equal states (same key and same positions).
        next_level.dedup_by(|a, b| a.key == b.key && a.positions == b.positions);

        next_level
    }

    /// Prune children that exclusively match words with strictly shorter recorded results.
    ///
    /// Arguments:
    ///
    /// - TODO:
    ///
    /// Returns:
    ///
    /// - TODO:
    fn prune_children(
        &self,
        mut next_level: Vec<BFSState>,
        results: &[Option<String>],
    ) -> Vec<BFSState> {
        next_level.retain(|state| {
            let key_len = state.key.len();
            let matched_indices: Vec<usize> = state
                .positions
                .iter()
                .enumerate()
                .filter_map(|(i, p)| match p {
                    PositionState::Matched(_) => Some(i),
                    _ => None,
                })
                .collect();

            if matched_indices.is_empty() {
                return true;
            }

            if matched_indices.iter().any(|&i| {
                results[i]
                    .as_ref()
                    .map_or(true, |existing| existing.len() >= key_len)
            }) {
                return true;
            }

            false
        });
        next_level
    }

    /// Deterministically sort next_level states by (key length, key, occurrence vectors, positions).
    ///
    /// Arguments:
    ///
    /// - TODO:
    ///
    /// Returns:
    ///
    /// - TODO:
    fn sort_next_level(&self, mut next_level: Vec<BFSState>) -> Vec<BFSState> {
        next_level.sort_by(|a, b| {
            let len_cmp = a.key.len().cmp(&b.key.len());
            if len_cmp != std::cmp::Ordering::Equal {
                return len_cmp;
            }
            let key_cmp = a.key.cmp(&b.key);
            if key_cmp != std::cmp::Ordering::Equal {
                return key_cmp;
            }
            let a_first = a
                .positions
                .iter()
                .enumerate()
                .find(|(_, p)| matches!(p, PositionState::Matched(_)))
                .map(|(i, _)| i);
            let b_first = b
                .positions
                .iter()
                .enumerate()
                .find(|(_, p)| matches!(p, PositionState::Matched(_)))
                .map(|(i, _)| i);

            match (a_first, b_first) {
                (Some(ai), Some(bi)) if ai == bi => {
                    let a_vec = self.occurrence_vector_for(ai, &a.key);
                    let b_vec = self.occurrence_vector_for(bi, &b.key);
                    a_vec.cmp(&b_vec)
                }
                _ => a.positions.iter().cmp(&b.positions),
            }
        });
        next_level
    }

    /// Process a single BFS level in parallel and return the merged next-level states.
    ///
    /// This orchestrates:
    /// - parallel per-state work,
    /// - deterministic merging of unique candidates,
    /// - collection, deduplication, pruning and sorting of children.
    ///
    /// Arguments:
    ///
    /// - TODO:
    ///
    /// Returns:
    ///
    /// - TODO:
    fn process_level_and_advance(
        &self,
        cur_level: Vec<BFSState>,
        results: &mut Vec<Option<String>>,
    ) -> Vec<BFSState> {
        let per_state = self.per_state_work(&cur_level);
        self.merge_uniques(&per_state, results);
        let children = self.collect_and_dedup_children(per_state);
        let pruned = self.prune_children(children, results);
        self.sort_next_level(pruned)
    }

    /// Finds the minimal unique abbreviation for each word in `words`.
    ///
    /// This function orchestrates a level-synchronous BFS. The per-level heavy
    /// work is delegated to `process_level_and_advance`, which runs state work
    /// in parallel and performs deterministic merging/pruning on the main thread.
    ///
    /// Arguments:
    ///
    /// - TODO:
    ///
    /// Returns:
    ///
    /// - TODO:
    pub(crate) fn find(words: &[&str]) -> Vec<String> {
        if words.is_empty() {
            return Vec::new();
        }
        let finder = Self::new(words);

        let mut results: Vec<Option<String>> = vec![None; finder.words.len()];
        let mut cur_level: Vec<BFSState> = vec![finder.build_initial_state()];

        while !cur_level.is_empty() {
            cur_level = finder.process_level_and_advance(cur_level, &mut results);
        }

        results
            .into_iter()
            .map(|opt| opt.unwrap_or_default())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_af_build_positions_maps() {
        assert_eq!(
            AbbrevFinder::build_position_maps(&["fire", "rare"]),
            vec![
                vec![
                    HashMap::from([('f', 0), ('i', 1), ('r', 2), ('e', 3)]),
                    HashMap::from([('i', 1), ('r', 2), ('e', 3)]),
                    HashMap::from([('r', 2), ('e', 3)]),
                    HashMap::from([('e', 3)]),
                    HashMap::new(),
                ],
                vec![
                    HashMap::from([('r', 0), ('a', 1), ('e', 3)]),
                    HashMap::from([('r', 2), ('a', 1), ('e', 3),]),
                    HashMap::from([('r', 2), ('e', 3)]),
                    HashMap::from([('e', 3)]),
                    HashMap::new(),
                ],
            ]
        );
    }

    #[test]
    fn test_build_initial_state() {
        let finder = AbbrevFinder::new(&["_", "_"]);
        let state = finder.build_initial_state();
        assert_eq!(state.key, "");
        assert!(
            state
                .positions
                .iter()
                .all(|position| *position == PositionState::Unexplored)
        );
    }

    #[test]
    fn test_new_abbrev_finder() {
        let finder = AbbrevFinder::new(&["fire", "earth"]);
        assert_eq!(finder.words, vec!["fire".to_string(), "earth".to_string()]);
        assert_eq!(finder.position_maps.len(), 2);
    }

    #[test]
    fn test_extend_state_with_char() {
        let finder = AbbrevFinder::new(&["fire", "earth"]);
        let initial = finder.build_initial_state();
        let f_state = finder.extend_state_with_char(&initial, 'f');
        assert_eq!(f_state.key, "f");
        assert_eq!(f_state.positions[0], PositionState::Matched(0));
        assert_eq!(f_state.positions[1], PositionState::Exhausted);
        let fz_state = finder.extend_state_with_char(&f_state, 'z');
        assert_eq!(fz_state.key, "fz");
        assert_eq!(fz_state.positions[0], PositionState::Exhausted);
        assert_eq!(fz_state.positions[1], PositionState::Exhausted);
    }

    #[test]
    fn test_compute_next_positions() {
        let finder = AbbrevFinder::new(&["fire", "rare"]);
        let positions = vec![PositionState::Unexplored, PositionState::Unexplored];
        let (next, next_count) = finder.compute_next_positions(&positions, 'r');
        assert_eq!(
            next,
            vec![PositionState::Matched(2), PositionState::Matched(0)]
        );
        assert_eq!(next_count, 2);

        let (missing, missing_count) = finder.compute_next_positions(&positions, 'z');
        assert_eq!(
            missing,
            vec![PositionState::Exhausted, PositionState::Exhausted]
        );
        assert_eq!(missing_count, 0);

        let f_positions = vec![PositionState::Matched(0), PositionState::Exhausted];
        let (missing2, missing2_count) = finder.compute_next_positions(&f_positions, 'r');
        assert_eq!(
            missing2,
            vec![PositionState::Matched(2), PositionState::Exhausted]
        );
        assert_eq!(missing2_count, 1);
    }

    #[test]
    fn test_is_unique_match() {
        let finder = AbbrevFinder::new(&["_", "_"]);
        // helper to build a BFSState from position vector for is_unique_match checks
        let mk_state = |positions: Vec<PositionState>| BFSState {
            key: String::new(),
            matched_count: positions
                .iter()
                .filter(|p| matches!(p, PositionState::Matched(_)))
                .count(),
            positions,
        };

        assert!(finder.is_unique_match(&mk_state(vec![
            PositionState::Matched(0),
            PositionState::Exhausted
        ])));
        assert!(finder.is_unique_match(&mk_state(vec![
            PositionState::Unexplored,
            PositionState::Matched(0)
        ])));
        assert!(!finder.is_unique_match(&mk_state(vec![
            PositionState::Unexplored,
            PositionState::Exhausted
        ])));
        assert!(!finder.is_unique_match(&mk_state(vec![
            PositionState::Matched(0),
            PositionState::Matched(1)
        ])));
        assert!(!finder.is_unique_match(&mk_state(vec![
            PositionState::Exhausted,
            PositionState::Exhausted
        ])));
    }

    #[test]
    fn test_occurrence_vector_for() {
        let finder = AbbrevFinder::new(&["abaa", "abcd"]);

        assert_eq!(finder.occurrence_vector_for(0, "aa"), vec![0, 2]);
        assert_eq!(finder.occurrence_vector_for(1, "ad"), vec![0, 3]);
        assert_eq!(finder.occurrence_vector_for(0, "az"), Vec::<usize>::new());
        assert_eq!(finder.occurrence_vector_for(0, ""), Vec::<usize>::new());
    }

    #[test]
    fn test_init_find_subsequence() {
        let finder = AbbrevFinder::new(&["ab", "bcd", "abc", "xbc", "bcd"]);
        assert_eq!(finder.init_find_subsequence(), vec![0, 1, 4]);
    }

    #[test]
    fn test_next_chars() {
        let finder = AbbrevFinder::new(&["abca", "bcab"]);
        let positions = vec![PositionState::Unexplored, PositionState::Unexplored];
        let chars = finder.next_chars(&positions);
        assert_eq!(chars.len(), 3);
        assert!(chars.contains(&'a'));
        assert!(chars.contains(&'b'));
        assert!(chars.contains(&'c'));

        // compute_next_positions returns (Vec<PositionState>, usize)
        let (state_after_c, _cnt_after_c) = finder.compute_next_positions(&positions, 'c');
        let chars_after_c = finder.next_chars(&state_after_c);
        assert_eq!(chars_after_c.len(), 2);
        assert!(chars_after_c.contains(&'a'));
        assert!(chars_after_c.contains(&'b'));
    }

    #[test]
    fn test_build_position_chars() {
        let finder = AbbrevFinder::new(&["abca", "bcab"]);
        // For word "abca" length 4 there should be 5 position entries
        assert_eq!(finder.position_chars[0].len(), 5);
        // position 0 must contain at least {'a','b','c'}
        let p0 = &finder.position_chars[0][0];
        assert_eq!(p0.len(), 3);
        assert!(p0.contains(&'a'));
        assert!(p0.contains(&'b'));
        assert!(p0.contains(&'c'));

        let p1 = &finder.position_chars[1][2];
        assert_eq!(p1.len(), 2);
        assert!(p1.contains(&'a'));
        assert!(p1.contains(&'b'));
        // the final sentinel position should be empty
        assert!(finder.position_chars[0][4].is_empty());
    }

    #[test]
    fn test_record_if_unique_match() {
        let finder = AbbrevFinder::new(&["abaa", "abcd"]);
        let initial_state = finder.build_initial_state();
        let mut bfs_state = initial_state.clone();
        let mut results = vec![None; 2];
        assert_eq!(
            finder.record_if_unique_match(&mut bfs_state, &mut results),
            false
        );
        assert_eq!(bfs_state, initial_state);
        assert_eq!(results, [None, None]);

        let mut c_state = finder.extend_state_with_char(&bfs_state, 'c');
        assert_eq!(
            finder.record_if_unique_match(&mut c_state, &mut results),
            true
        );
        assert_eq!(
            c_state,
            BFSState {
                key: "c".to_string(),
                matched_count: 1,
                positions: vec![PositionState::Exhausted, PositionState::Matched(2)]
            }
        );
        assert_eq!(results, vec![None, Some("c".to_string())]);
    }

    #[test]
    fn test_push_children() {
        let finder = AbbrevFinder::new(&["abca", "aba"]);

        let mut queue = VecDeque::<BFSState>::new();
        let a_positions = vec![PositionState::Matched(0), PositionState::Matched(0)];
        let a_state = BFSState {
            key: "a".to_string(),
            matched_count: 2,
            positions: a_positions,
        };
        let b_positions = vec![PositionState::Matched(1), PositionState::Matched(1)];
        let b_state = BFSState {
            key: "b".to_string(),
            matched_count: 2,
            positions: b_positions,
        };
        let c_positions = vec![PositionState::Matched(2), PositionState::Exhausted];
        let c_state = BFSState {
            key: "c".to_string(),
            matched_count: 1,
            positions: c_positions,
        };
        finder.push_children(&finder.build_initial_state(), &mut queue);
        assert_eq!(queue.len(), 3);
        assert!(queue.contains(&a_state));
        assert!(queue.contains(&b_state));
        assert!(queue.contains(&c_state));

        queue = VecDeque::from([a_state.clone()]);
        finder.push_children(&c_state, &mut queue);
        assert_eq!(queue.len(), 2);
        assert_eq!(&queue[0], &a_state);
        assert_eq!(
            &queue[1],
            &BFSState {
                key: "ca".to_string(),
                matched_count: 1,
                positions: vec![PositionState::Matched(3), PositionState::Exhausted]
            }
        );
    }

    #[test]
    fn test_handle_state() {
        // Case 1: unique match is recorded and no children are pushed.
        let finder = AbbrevFinder::new(&["ab", "cd"]);
        // Build a state corresponding to the key "a" which matches only the first word.
        let initial = finder.build_initial_state();
        let a_state = finder.extend_state_with_char(&initial, 'a');
        let mut results = vec![None; 2];
        let mut queue = VecDeque::new();
        finder.handle_state(a_state, &mut results, &mut queue);
        assert_eq!(results[0], Some("a".to_string()));
        assert_eq!(results[1], None);
        // queue should remain empty because unique match is not expanded
        assert!(queue.is_empty());

        // Case 2: a non-unique state is pruned when all matched words already have strictly
        // shorter recorded results.
        let finder2 = AbbrevFinder::new(&["abc", "abd"]);
        let mut results2 = vec![None; 2];
        // Pre-populate results with short wins for both words ("a")
        results2[0] = Some("c".to_string());
        results2[1] = Some("d".to_string());

        // Create a state "ab" which matches both words but is strictly longer than existing "a"
        let initial2 = finder2.build_initial_state();
        let ab_state = finder2.extend_state_with_char(&initial2, 'a');
        let ab_state = finder2.extend_state_with_char(&ab_state, 'b');

        let mut queue2 = VecDeque::new();
        finder2.handle_state(ab_state, &mut results2, &mut queue2);

        // Since both matched words already have strictly shorter results, the state should be pruned.
        assert!(queue2.is_empty());
        // Results should be unchanged.
        assert_eq!(results2[0], Some("c".to_string()));
        assert_eq!(results2[1], Some("d".to_string()));
    }

    #[test]
    fn test_abbrev_finder() {
        assert_eq!(
            AbbrevFinder::find(&["fire", "earth", "wind", "water"]),
            vec!["f", "h", "n", "wa"],
        );

        assert_eq!(
            AbbrevFinder::find(&["dcba", "dc", "db", "ca"]),
            vec!["da", "", "", ""],
        );
        assert_eq!(
            AbbrevFinder::find(&["star", "stale", "stir", "tar", "spark"]),
            vec!["star", "l", "i", "", "p"],
        );
    }

    // Tests for newly extracted helpers to keep their behavior covered and
    // ensure each function stays under ~50 lines.
    #[test]
    fn test_per_state_work_and_merge() {
        let finder = AbbrevFinder::new(&["abca", "aba"]);
        let initial = finder.build_initial_state();
        let level = vec![initial.clone()];
        let per_state = finder.per_state_work(&level);
        // From initial both 'a','b','c' should be possible next chars -> children non-empty
        assert!(!per_state.is_empty());
        // No unique candidates at root
        assert!(per_state.iter().all(|(u, _)| u.is_empty()));

        let mut results = vec![None; 2];
        finder.merge_uniques(&per_state, &mut results);
        // still no results
        assert_eq!(results, vec![None, None]);
    }

    #[test]
    fn test_collect_dedup_prune_sort_pipeline() {
        let finder = AbbrevFinder::new(&["abaa", "abcd"]);
        // Build a synthetic per_state: one child 'a' and another 'a' duplicate
        let initial = finder.build_initial_state();
        let a1 = finder.extend_state_with_char(&initial, 'a');
        let a2 = finder.extend_state_with_char(&initial, 'a');
        let per_state: Vec<(Vec<(usize, String)>, Vec<BFSState>)> = vec![
            (Vec::new(), vec![a1.clone()]),
            (Vec::new(), vec![a2.clone()]),
        ];

        let collected = finder.collect_and_dedup_children(per_state);
        assert_eq!(collected.len(), 1); // deduped

        // If results already have a strictly shorter match for matched words, children pruned.
        let mut results = vec![None; 2];
        // simulate existing shorter result for second word
        results[1] = Some("a".to_string());
        let pruned = finder.prune_children(collected.clone(), &results);
        // 'a' matches both words; since one has equal length (not strictly shorter) it should be kept
        assert!(!pruned.is_empty());

        // Sorting stability: create two different keys and ensure deterministic ordering
        let mut coll = collected;
        let b_state = finder.extend_state_with_char(&initial, 'b');
        coll.push(b_state);
        let sorted = finder.sort_next_level(coll);
        // sorted first by key length then key; 'a' should come before 'b'
        assert!(sorted[0].key <= sorted[1].key);
    }
}
