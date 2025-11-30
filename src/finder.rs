use rayon::prelude::*;
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

type PerState = (Vec<(usize, String)>, Vec<BFSState>);
type PerStateVec = Vec<PerState>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbbrevFinder {
    /// The input words to abbreviate, owned as Strings in the original input order.
    /// Each entry corresponds to the same index used across lookup tables.
    words: Vec<String>,

    /// Per-word position -> (char -> first index >= position).
    ///
    /// - `position_maps[i][pos][c]` = first index in `words[i]` at or after `pos`
    ///   where `c` appears. Each word provides `len()+1` maps; the final map is empty.
    /// - Index positions in these vectors correspond to match search starts and must be preserved.
    position_maps: Vec<Vec<HashMap<char, usize>>>,

    /// Per-position cached distinct characters.
    ///
    /// - `position_chars[i][pos]` lists distinct chars present at or after `pos` in `words[i]`.
    /// - Same length convention as `position_maps` (len()+1), final entry empty.
    position_chars: Vec<Vec<Vec<char>>>,

    /// Indices of words that are subsequences of another word (computed at construction).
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
    /// Number of words currently Matched(_) in this state (kept for O(1) checks).
    matched_count: usize,
}

impl AbbrevFinder {
    /// Build per-word maps: `maps[i][pos][c]` = first index >= pos of `c` in word i.
    ///
    /// Arguments:
    ///
    /// - [`words`]: slice of input word strings to index.
    ///
    /// Returns:
    ///
    /// - [`Vec<Vec<HashMap<char, usize>>>`]: per-word position maps as described above.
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

    /// Build per-position sorted distinct-char lists for each word to iterate deterministically.
    ///
    /// Arguments:
    ///
    /// - [`maps`]: per-word position maps produced by `build_position_maps`.
    ///
    /// Returns:
    ///
    /// - [`Vec<Vec<Vec<char>>>`]: per-word per-position sorted distinct character lists.
    fn build_position_chars_from_maps(maps: &[Vec<HashMap<char, usize>>]) -> Vec<Vec<Vec<char>>> {
        let mut tables: Vec<Vec<Vec<char>>> = Vec::with_capacity(maps.len());
        for per_word_maps in maps {
            let mut table: Vec<Vec<char>> = Vec::with_capacity(per_word_maps.len());
            // For each position map, collect its keys, sort for determinism.
            for map in per_word_maps {
                let mut v: Vec<char> = map.keys().copied().collect();
                v.sort_unstable();
                table.push(v);
            }
            tables.push(table);
        }
        tables
    }

    /// Create the initial BFS state: empty key, all Unexplored.
    ///
    /// Returns:
    ///
    /// - [`BFSState`]: seed state with empty key and all words Unexplored.
    fn build_initial_state(&self) -> BFSState {
        let positions = vec![PositionState::Unexplored; self.words.len()];
        BFSState {
            key: String::new(),
            positions,
            matched_count: 0,
        }
    }

    /// Return indices of words that are a subsequence of some other word.
    ///
    /// Returns:
    ///
    /// - [`Vec<usize>`]: indices i such that `words[i]` is a subsequence of another word.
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

    /// Construct AbbrevFinder with cloned words and precomputed maps.
    ///
    /// Arguments:
    ///
    /// - [`words`]: slice of input words to manage.
    ///
    /// Returns:
    ///
    /// - [`Self`]: initialized AbbrevFinder with precomputed lookup tables.
    fn new(words: &[&str]) -> Self {
        let cloned: Vec<String> = words.iter().map(|word| (*word).to_string()).collect();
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

    /// Extend `current` by appending `next_char`, returning the new BFSState.
    ///
    /// Arguments:
    ///
    /// - [`current`]: reference to the BFSState to extend.
    /// - [`next_char`]: character to append to the state's key.
    ///
    /// Returns:
    ///
    /// - [`BFSState`]: new state after extension.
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

    /// Given current per-word positions, compute new positions after searching `next_char`.
    ///
    /// Arguments:
    ///
    /// - [`current_positions`]: slice of per-word PositionState for the current key.
    /// - [`next_char`]: character to search for in each word.
    ///
    /// Returns:
    ///
    /// - [`(Vec<PositionState>, usize)`]: updated per-word positions and matched count.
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

    /// Return true when exactly one word is Matched in `state`.
    ///
    /// Arguments:
    ///
    /// - [`state`]: BFSState to test for uniqueness.
    ///
    /// Returns:
    ///
    /// - [`bool`]: true when exactly one word is Matched.
    const fn is_unique_match(&self, state: &BFSState) -> bool {
        state.matched_count == 1
    }

    /// Return the occurrence index vector of `key` in `self.words[word_index]`.
    /// Returns empty vec when `key` does not match.
    ///
    /// Arguments:
    ///
    /// - [`word_index`]: index of the target word in `self.words`.
    /// - [`key`]: subsequence to locate within the target word.
    ///
    /// Returns:
    ///
    /// - [`Vec<usize>`]: match indices for each character in `key`, or empty vec on non-match.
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

    /// Return sorted candidate chars to extend `positions`.
    ///
    /// Arguments:
    ///
    /// - [`positions`]: current per-word PositionState slice.
    ///
    /// Returns:
    ///
    /// - [`Vec<char>`]: candidate characters that can extend the key.
    fn next_chars(&self, positions: &[PositionState]) -> Vec<char> {
        // Use per-position char lists and SmallVec fast path.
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
            for &ch in &self.position_chars[index][search_start] {
                if !need_set {
                    if !candidates.contains(&ch) {
                        candidates.push(ch);
                        if candidates.len() >= 16 {
                            // switch to HashSet to avoid O(n^2) behavior for many candidates
                            need_set = true;
                            for c in candidates.iter().copied() {
                                let _ = seen_set.insert(c);
                            }
                        }
                    }
                } else if seen_set.insert(ch) {
                    candidates.push(ch);
                }
            }
        }

        candidates.into_iter().collect()
    }

    /// Per-state parallel work: produce unique candidates and children for each BFSState.
    ///
    /// Arguments:
    ///
    /// - [`cur_level`]: slice of BFSState entries at the current BFS level.
    ///
    /// Returns:
    ///
    /// - [`PerStateVec`]: per-state tuples of (unique candidates, children states).
    fn per_state_work(&self, cur_level: &[BFSState]) -> PerStateVec {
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
                    }
                    return (Vec::new(), Vec::new());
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

    /// Merge unique candidates into `results`, applying length and occurrence-vector tie-breaks.
    ///
    /// Arguments:
    ///
    /// - [`per_state`]: per-state results produced by `per_state_work`.
    /// - [`results`]: mutable slice of current results to update.
    fn merge_uniques(&self, per_state: &PerStateVec, results: &mut [Option<String>]) {
        for (uniques, _) in per_state {
            for (idx, key) in uniques {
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

    /// Collect children from per-state results, deduplicate by (key, positions) and return them.
    ///
    /// Arguments:
    ///
    /// - [`per_state`]: per-state tuples produced by `per_state_work`.
    ///
    /// Returns:
    ///
    /// - [`Vec<BFSState>`]: deduplicated children states for the next BFS level.
    fn collect_and_dedup_children(&self, per_state: PerStateVec) -> Vec<BFSState> {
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

    /// Remove states whose matched words all already have strictly shorter results.
    ///
    /// Arguments:
    ///
    /// - [`next_level`]: candidate next-level BFS states.
    /// - [`results`]: current results used to determine pruning eligibility.
    ///
    /// Returns:
    ///
    /// - [`Vec<BFSState>`]: pruned next-level states.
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
                    .is_none_or(|existing| existing.len() >= key_len)
            }) {
                return true;
            }

            false
        });
        next_level
    }

    /// Sort `next_level` deterministically by (key length, key, then occurrence vectors / positions).
    ///
    /// Arguments:
    ///
    /// - [`next_level`]: candidate next-level BFS states.
    ///
    /// Returns:
    ///
    /// - [`Vec<BFSState>`]: deterministically ordered states.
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

    /// Run one BFS level: parallel work, merge uniques, collect/dedup/prune/sort children.
    ///
    /// Arguments:
    ///
    /// - [`cur_level`]: current BFS level states to process.
    /// - [`results`]: mutable slice of current results to update.
    ///
    /// Returns:
    ///
    /// - [`Vec<BFSState>`]: next-level BFS states after processing.
    fn process_level_and_advance(
        &self,
        cur_level: Vec<BFSState>,
        results: &mut [Option<String>],
    ) -> Vec<BFSState> {
        let per_state = self.per_state_work(&cur_level);
        self.merge_uniques(&per_state, results);
        let children = self.collect_and_dedup_children(per_state);
        let pruned = self.prune_children(children, results);
        self.sort_next_level(pruned)
    }

    /// Compute minimal unique subsequence abbreviations for `words`.
    ///
    /// Uses level-synchronous BFS until all states are exhausted.
    ///
    /// Arguments:
    ///
    /// - [`words`]: slice of input words to abbreviate.
    ///
    /// Returns:
    ///
    /// - [`Vec<String>`]: abbreviation for each input word (empty string when none).
    pub(crate) fn find(words: &[&str]) -> Vec<String> {
        if words.is_empty() {
            return Vec::new();
        }
        let finder = Self::new(words);

        let mut results: Vec<Option<String>> = vec![None; finder.words.len()];
        let mut cur_level: Vec<BFSState> = vec![finder.build_initial_state()];

        while !cur_level.is_empty() {
            cur_level = finder.process_level_and_advance(cur_level, &mut results[..]);
        }

        results.into_iter().map(Option::unwrap_or_default).collect()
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

    // Helper tests for small extracted functions.
    #[test]
    fn test_per_state_work_and_merge() {
        let finder = AbbrevFinder::new(&["abca", "aba"]);
        let initial = finder.build_initial_state();
        let level = vec![initial];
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
        let per_state: PerStateVec = vec![(Vec::new(), vec![a1]), (Vec::new(), vec![a2])];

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
