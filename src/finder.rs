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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
        }
    }

    /// Creates an `AbbrevFinder` backed by cloned words and their lookup maps.
    ///
    /// Arguments:
    ///
    /// - `words`: The words that should be abbreviated.
    fn new(words: &[&str]) -> Self {
        let cloned = words.iter().map(|word| word.to_string()).collect();
        let position_maps = Self::build_position_maps(words);
        Self {
            words: cloned,
            position_maps,
        }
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
        let next_positions = self.compute_next_positions(&current.positions, next_char);
        let key = {
            let mut k = current.key.clone();
            k.push(next_char);
            k
        };
        BFSState {
            key,
            positions: next_positions,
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
    ) -> Vec<PositionState> {
        // If any word is already Matched, we are in a "started" state and
        // Unexplored words must not begin matching in the middle of the key.
        let any_matched = current_positions
            .iter()
            .any(|p| matches!(p, PositionState::Matched(_)));

        current_positions
            .iter()
            .enumerate()
            .map(|(index, state)| match state {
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
            })
            .collect()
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
    fn is_unique_match(&self, positions: &[PositionState]) -> bool {
        positions
            .iter()
            .filter(|position| matches!(position, PositionState::Matched(_)))
            .count()
            == 1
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
    fn next_chars(&self, positions: &[PositionState]) -> Vec<char> {
        let mut candidates: HashSet<char> = HashSet::new();
        for (index, position) in positions.iter().enumerate() {
            let search_start = match position {
                PositionState::Matched(pos) => pos + 1,
                PositionState::Unexplored => 0,
                PositionState::Exhausted => continue,
            };
            if search_start >= self.position_maps[index].len() {
                continue;
            }
            // insert each character seen at or after search_start into the set
            for (&ch, _) in self.position_maps[index][search_start].iter() {
                let _ = candidates.insert(ch);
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
        if !self.is_unique_match(&state.positions) {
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

        // Otherwise expand children in a deterministic, position-preference order.
        self.push_children(&state, queue);
    }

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
    /// - TOOD:
    pub(crate) fn find(words: &[&str]) -> Vec<String> {
        if words.is_empty() {
            return Vec::new();
        }
        let finder = Self::new(words);

        let mut results: Vec<Option<String>> = vec![None; finder.words.len()];

        let mut queue: VecDeque<BFSState> = VecDeque::new();
        queue.push_back(finder.build_initial_state());

        while let Some(state) = queue.pop_front() {
            // Delegate handling of the popped BFS state to a helper method.
            finder.handle_state(state, &mut results, &mut queue);
        }

        // Fallback: for any word not found (shouldn't happen for tests), use empty string.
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
        let next = finder.compute_next_positions(&positions, 'r');
        assert_eq!(
            next,
            vec![PositionState::Matched(2), PositionState::Matched(0)]
        );
        let missing = finder.compute_next_positions(&positions, 'z');
        assert_eq!(
            missing,
            vec![PositionState::Exhausted, PositionState::Exhausted]
        );

        let f_positions = vec![PositionState::Matched(0), PositionState::Exhausted];
        let missing = finder.compute_next_positions(&f_positions, 'r');
        assert_eq!(
            missing,
            vec![PositionState::Matched(2), PositionState::Exhausted]
        );
    }

    #[test]
    fn test_is_unique_match() {
        let finder = AbbrevFinder::new(&["_", "_"]);
        assert!(finder.is_unique_match(&[PositionState::Matched(0), PositionState::Exhausted]));
        assert!(finder.is_unique_match(&[PositionState::Unexplored, PositionState::Matched(0)]));
        assert!(!finder.is_unique_match(&[PositionState::Unexplored, PositionState::Exhausted]));
        assert!(!finder.is_unique_match(&[PositionState::Matched(0), PositionState::Matched(1)]));
        assert!(!finder.is_unique_match(&[PositionState::Exhausted, PositionState::Exhausted]));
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
    fn test_next_chars() {
        let finder = AbbrevFinder::new(&["abca", "bcab"]);
        let positions = vec![PositionState::Unexplored, PositionState::Unexplored];
        let chars = finder.next_chars(&positions);
        assert_eq!(chars.len(), 3);
        assert!(chars.contains(&'a'));
        assert!(chars.contains(&'b'));
        assert!(chars.contains(&'c'));

        let state_after_c = finder.compute_next_positions(&positions, 'c');
        let chars_after_c = finder.next_chars(&state_after_c);
        assert_eq!(chars_after_c.len(), 2);
        assert!(chars_after_c.contains(&'a'));
        assert!(chars_after_c.contains(&'b'));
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
                positions: vec![PositionState::Exhausted, PositionState::Matched(2)]
            }
        );
        assert_eq!(results, vec![None, Some("c".to_string())]);
    }

    #[test]
    fn test_push_children() {
        let finder = AbbrevFinder::new(&["abca", "aba"]);

        let mut queue = VecDeque::<BFSState>::new();
        let a_state = BFSState {
            key: "a".to_string(),
            positions: vec![PositionState::Matched(0), PositionState::Matched(0)],
        };
        let b_state = BFSState {
            key: "b".to_string(),
            positions: vec![PositionState::Matched(1), PositionState::Matched(1)],
        };
        let c_state = BFSState {
            key: "c".to_string(),
            positions: vec![PositionState::Matched(2), PositionState::Exhausted],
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
}
