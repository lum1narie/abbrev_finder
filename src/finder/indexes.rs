use std::collections::HashMap;

/// Build per-word maps: `maps[i][pos][c]` = first index >= pos of `c` in word i.
///
/// Arguments:
///
/// - [`words`]: slice of input word strings to index.
///
/// Returns:
///
/// - [`Vec<Vec<HashMap<char, usize>>>`]: per-word position maps as described above.
pub fn build_position_maps(words: &[&str]) -> Vec<Vec<HashMap<char, usize>>> {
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
pub fn build_position_chars_from_maps(
    maps: &[Vec<HashMap<char, usize>>],
) -> Vec<Vec<Vec<char>>> {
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
