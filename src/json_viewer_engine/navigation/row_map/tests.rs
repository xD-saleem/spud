use super::*;
use proptest::prelude::*;
use std::collections::BTreeSet;

/// Test tree: every node's child count is derived deterministically from its path.
fn count(path: &[u64]) -> u64 {
    if path.len() >= 4 {
        return 0;
    }
    let h = path
        .iter()
        .fold(7u64, |a, &o| a.wrapping_mul(31).wrapping_add(o));
    h % 5
}

/// Brute force: visible rows via DFS over the expanded set.
fn visible(expanded: &BTreeSet<Vec<u64>>, root_n: u64) -> Vec<Vec<u64>> {
    fn go(p: &mut Vec<u64>, n: u64, exp: &BTreeSet<Vec<u64>>, out: &mut Vec<Vec<u64>>) {
        for o in 0..n {
            p.push(o);
            out.push(p.clone());
            if exp.contains(p) {
                go(p, count(p), exp, out);
            }
            p.pop();
        }
    }
    let mut out = Vec::new();
    go(&mut Vec::new(), root_n, expanded, &mut out);
    out
}

#[test]
fn expanded_paths_are_preorder_and_ancestor_closed() {
    let mut m = RowModel::new(5);
    for p in [&[3u64][..], &[1], &[1, 2], &[1, 0], &[1, 2, 4], &[3, 0]] {
        assert!(m.expand(p, 6), "{p:?}");
    }
    let all = m.expanded_paths(usize::MAX);
    let want: Vec<Vec<u64>> = vec![
        vec![1],
        vec![1, 0],
        vec![1, 2],
        vec![1, 2, 4],
        vec![3],
        vec![3, 0],
    ];
    assert_eq!(all, want);
    // Limit: the prefix is ancestor-closed as well.
    assert_eq!(m.expanded_paths(3), want[..3].to_vec());
    assert!(m.expanded_paths(0).is_empty());
}

fn check(m: &RowModel, expanded: &BTreeSet<Vec<u64>>, root_n: u64) {
    let rows = visible(expanded, root_n);
    assert_eq!(m.row_count(), rows.len() as u64);
    for (r, p) in rows.iter().enumerate() {
        assert_eq!(m.resolve(r as u64).as_ref(), Some(p), "resolve({r})");
        assert_eq!(m.row_of(p), Some(r as u64), "row_of({p:?})");
    }
    assert_eq!(m.resolve(rows.len() as u64), None);
}

#[test]
fn reveal_expands_only_the_target_ancestors() {
    let mut m = RowModel::new(1000);
    m.expand(&[3], 50);
    let before = m.expanded_count();
    let row = m.reveal(&[500, 7, 2], |p| match p {
        [500] => 20,
        [500, 7] => 9,
        _ => 0,
    });
    // Only [500] and [500,7] were expanded; the target [500,7,2] was not, nor any other
    // branch.
    assert_eq!(m.expanded_count(), before + 2);
    assert!(m.is_expanded(&[500]) && m.is_expanded(&[500, 7]));
    assert!(!m.is_expanded(&[500, 7, 2]));
    assert_eq!(row, Some(50 + 500 + 1 + 7 + 1 + 2));
    assert_eq!(m.resolve(row.unwrap()), Some(vec![500, 7, 2]));
}

#[test]
fn growing_root_and_deep_chain() {
    let mut m = RowModel::new(10);
    assert!(m.set_count(&[], 1_000_000));
    assert_eq!(m.row_count(), 1_000_000);
    // 50,000-deep chain: iterative mutation, no stack overflow.
    let path: Vec<u64> = vec![0; 50_000];
    assert_eq!(m.reveal(&path, |_| 1), Some(49_999));
    assert_eq!(m.row_count(), 1_000_000 + 49_999);
    assert!(m.collapse(&[0]));
    assert_eq!(m.row_count(), 1_000_000);
}

#[test]
fn expand_all_respects_limits() {
    let mut m = RowModel::new(3);
    let added = m.expand_all(&[1], 50, 10, 3, |p| {
        (0..count(p).max(4)).map(|o| (o, 4)).collect()
    });
    assert_eq!(added, 10);
    assert_eq!(m.expanded_count(), 10);
}

#[test]
fn splice_children_shifts_and_drops_expanded_kids() {
    let mut m = RowModel::new(4);
    m.expand(&[1], 10);
    for o in [2u64, 5, 7] {
        m.expand(&[1, o], 3);
    }
    m.expand(&[1, 7, 0], 2);
    // Under [1]: delete the 5th (removed 1) and insert two new ones in its place.
    assert!(m.splice_children(&[1], 5, 1, 2));
    assert!(m.is_expanded(&[1, 2]));
    assert!(!m.is_expanded(&[1, 5]));
    assert!(m.is_expanded(&[1, 8]) && m.is_expanded(&[1, 8, 0]));
    assert!(!m.is_expanded(&[1, 7]));
    // rows: 4 root + 11 children + 3 + 3 + 2
    assert_eq!(m.row_count(), 4 + 11 + 3 + 3 + 2);
    // Root-level insert and delete.
    assert!(m.splice_children(&[], 0, 0, 1));
    assert!(m.is_expanded(&[2, 8, 0]));
    assert!(m.splice_children(&[], 2, 1, 0));
    assert_eq!(m.row_count(), 4);
    assert!(!m.splice_children(&[3], 0, 0, 1), "container not expanded");
}

proptest! {
    #[test]
    fn matches_brute_force(ops in prop::collection::vec((prop::collection::vec(0u64..5, 1..4), any::<bool>()), 0..40)) {
        let root_n = 6;
        let mut m = RowModel::new(root_n);
        let mut expanded: BTreeSet<Vec<u64>> = BTreeSet::new();
        for (path, expand) in ops {
            // apply only to a valid, visible node (as the UI does)
            let valid = path.iter().enumerate().all(|(d, &o)| o < if d == 0 { root_n } else { count(&path[..d]) })
                && (1..path.len()).all(|d| expanded.contains(&path[..d]));
            if !valid { continue; }
            if expand && count(&path) > 0 {
                m.expand(&path, count(&path));
                expanded.insert(path);
            } else {
                m.collapse(&path);
                expanded.retain(|p| !p.starts_with(&path));
            }
            check(&m, &expanded, root_n);
        }
    }
}
