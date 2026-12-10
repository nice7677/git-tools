use super::types::{CommitInfo, GraphEdge, GraphRow};

/// Assign lanes for a topo-ordered commit list.
///
/// Row geometry: `edges_up` run from the lane position at the row's top boundary to the row's
/// center; `edges_down` from the center to the lane position at the bottom boundary. Lanes keep
/// their index while alive, so pass-through lines are straight. The first parent always continues
/// in the commit's own lane; lanes that wait for the same commit converge into it at its row.
pub fn compute_graph(commits: &[CommitInfo]) -> Vec<GraphRow> {
    let mut lanes: Vec<Option<(&str, u16)>> = Vec::new();
    let mut next_color: u16 = 0;
    let mut rows = Vec::with_capacity(commits.len());

    let alloc = |lanes: &mut Vec<Option<(&str, u16)>>| -> usize {
        match lanes.iter().position(|l| l.is_none()) {
            Some(i) => i,
            None => {
                lanes.push(None);
                lanes.len() - 1
            }
        }
    };

    for c in commits {
        let hash = c.hash.as_str();
        let found = lanes.iter().position(|l| matches!(l, Some((h, _)) if *h == hash));
        let (my, color) = match found {
            Some(i) => (i, lanes[i].unwrap().1),
            None => {
                let i = alloc(&mut lanes);
                let col = next_color;
                next_color = next_color.wrapping_add(1);
                (i, col)
            }
        };

        // top half
        let mut edges_up = Vec::new();
        for (j, l) in lanes.iter().enumerate() {
            if let Some((h, col)) = l {
                if *h == hash {
                    edges_up.push(GraphEdge { from_lane: j as u16, to_lane: my as u16, color: *col });
                } else {
                    edges_up.push(GraphEdge { from_lane: j as u16, to_lane: j as u16, color: *col });
                }
            }
        }

        // release every lane waiting for this commit
        for l in lanes.iter_mut() {
            if matches!(l, Some((h, _)) if *h == hash) {
                *l = None;
            }
        }
        let passthrough: Vec<usize> = lanes.iter().enumerate().filter(|(_, l)| l.is_some()).map(|(j, _)| j).collect();

        // parents
        let mut targets: Vec<usize> = Vec::new();
        for (pi, p) in c.parents.iter().enumerate() {
            let p = p.as_str();
            if pi == 0 {
                lanes[my] = Some((p, color));
                targets.push(my);
            } else if let Some(k) = lanes.iter().position(|l| matches!(l, Some((h, _)) if *h == p)) {
                if !targets.contains(&k) {
                    targets.push(k);
                }
            } else {
                let k = alloc(&mut lanes);
                lanes[k] = Some((p, next_color));
                next_color = next_color.wrapping_add(1);
                targets.push(k);
            }
        }

        // bottom half
        let mut edges_down = Vec::new();
        for j in passthrough {
            if let Some((_, col)) = lanes[j] {
                edges_down.push(GraphEdge { from_lane: j as u16, to_lane: j as u16, color: col });
            }
        }
        for k in targets {
            if let Some((_, col)) = lanes[k] {
                edges_down.push(GraphEdge { from_lane: my as u16, to_lane: k as u16, color: col });
            }
        }

        while matches!(lanes.last(), Some(None)) {
            lanes.pop();
        }
        rows.push(GraphRow { lane: my as u16, color, edges_up, edges_down });
    }
    rows
}
