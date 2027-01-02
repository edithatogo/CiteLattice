//! Graph summary statistics, centralities, brokerage, communities and ego networks.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

/// Undirected simple graph edge `(a, b)` with positive weight.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UndirectedEdge {
    /// Source node label.
    pub a: String,
    /// Target node label.
    pub b: String,
    /// Positive edge weight.
    pub weight: f64,
}

/// Global structural statistics for a graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphStatistics {
    /// Number of nodes.
    pub node_count: usize,
    /// Number of edges.
    pub edge_count: usize,
    /// Undirected density: $2m / (n(n-1))$, or `0.0` when $n < 2$.
    pub density: f64,
    /// Number of connected components.
    pub connected_components: usize,
    /// Global transitivity (3 × triangles / connected triples).
    pub transitivity: f64,
}

/// Node-level centrality, influence and brokerage scores.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeCentrality {
    /// Node identifier.
    pub id: String,
    /// Degree (number of distinct neighbours).
    pub degree: usize,
    /// Weighted strength (sum of incident edge weights).
    pub strength: f64,
    /// Unnormalised Brandes betweenness centrality.
    pub betweenness: f64,
    /// Closeness centrality over reachable nodes.
    pub closeness: f64,
    /// `PageRank` score.
    pub pagerank: f64,
    /// HITS hub score.
    pub hub: f64,
    /// HITS authority score.
    pub authority: f64,
    /// SALSA authority score.
    pub salsa_authority: f64,
    /// Burt network constraint (lower indicates stronger brokerage).
    pub burt_constraint: f64,
    /// Burt effective size.
    pub effective_size: f64,
}

/// Community assignment with exact Newman–Girvan modularity $Q$.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommunityPartition {
    /// Number of distinct communities.
    pub community_count: usize,
    /// Weighted modularity $Q \in [-0.5, 1.0]$.
    pub modularity: f64,
    /// Sorted node-to-community ID mapping.
    pub assignments: BTreeMap<String, usize>,
}

/// Ego network centred on a focal node up to `radius` hops.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EgoNetwork {
    /// Focal node identifier.
    pub center: String,
    /// Maximum hop radius.
    pub radius: usize,
    /// Nodes within `radius` hops of `center`.
    pub nodes: Vec<String>,
    /// Induced edges among `nodes`.
    pub edges: Vec<UndirectedEdge>,
}

type IndexedGraph = (
    Vec<String>,
    BTreeMap<String, usize>,
    Vec<BTreeMap<usize, f64>>,
);

fn build_adj(nodes: &[String], edges: &[UndirectedEdge]) -> IndexedGraph {
    let mut labels: BTreeSet<String> = nodes.iter().cloned().collect();
    for e in edges {
        labels.insert(e.a.clone());
        labels.insert(e.b.clone());
    }
    let ordered: Vec<String> = labels.into_iter().collect();
    let idx: BTreeMap<String, usize> = ordered
        .iter()
        .enumerate()
        .map(|(i, s)| (s.clone(), i))
        .collect();
    let mut adj = vec![BTreeMap::<usize, f64>::new(); ordered.len()];
    for e in edges {
        if e.a == e.b || e.weight <= 0.0 || !e.weight.is_finite() {
            continue;
        }
        let u = idx[&e.a];
        let v = idx[&e.b];
        *adj[u].entry(v).or_default() += e.weight;
        *adj[v].entry(u).or_default() += e.weight;
    }
    (ordered, idx, adj)
}

/// Compute global structural statistics for an undirected graph.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn graph_statistics(nodes: &[String], edges: &[UndirectedEdge]) -> GraphStatistics {
    let (ordered, _, adj) = build_adj(nodes, edges);
    let n = ordered.len();
    let m: usize = adj.iter().map(BTreeMap::len).sum::<usize>() / 2;
    let density = if n >= 2 {
        (2.0 * m as f64) / (n as f64 * (n - 1) as f64)
    } else {
        0.0
    };
    let mut seen = vec![false; n];
    let mut components = 0_usize;
    for start in 0..n {
        if seen[start] {
            continue;
        }
        components += 1;
        let mut q = VecDeque::from([start]);
        seen[start] = true;
        while let Some(u) = q.pop_front() {
            for &v in adj[u].keys() {
                if !seen[v] {
                    seen[v] = true;
                    q.push_back(v);
                }
            }
        }
    }
    let mut closed_triples = 0_u64;
    let mut open_triples = 0_u64;
    for u in 0..n {
        let nbrs: Vec<usize> = adj[u].keys().copied().collect();
        let d = nbrs.len();
        if d < 2 {
            continue;
        }
        open_triples += (d * (d - 1) / 2) as u64;
        for (i, &v) in nbrs.iter().enumerate() {
            for &w in nbrs.iter().skip(i + 1) {
                if adj[v].contains_key(&w) {
                    closed_triples += 1;
                }
            }
        }
    }
    let transitivity = if open_triples > 0 {
        closed_triples as f64 / open_triples as f64
    } else {
        0.0
    };
    GraphStatistics {
        node_count: n,
        edge_count: m,
        density,
        connected_components: components,
        transitivity,
    }
}

fn brandes_and_closeness(adj: &[BTreeMap<usize, f64>]) -> (Vec<f64>, Vec<f64>) {
    let n = adj.len();
    let mut betweenness = vec![0.0_f64; n];
    let mut closeness = vec![0.0_f64; n];
    for s in 0..n {
        let mut stack = Vec::with_capacity(n);
        let mut preds = vec![Vec::<usize>::new(); n];
        let mut sigma = vec![0.0_f64; n];
        sigma[s] = 1.0;
        let mut dist = vec![-1_i64; n];
        dist[s] = 0;
        let mut q = VecDeque::from([s]);
        while let Some(v) = q.pop_front() {
            stack.push(v);
            for &w in adj[v].keys() {
                if dist[w] < 0 {
                    dist[w] = dist[v] + 1;
                    q.push_back(w);
                }
                if dist[w] == dist[v] + 1 {
                    sigma[w] += sigma[v];
                    preds[w].push(v);
                }
            }
        }
        let mut reachable = 0_usize;
        let mut dist_sum = 0_i64;
        for (i, &d) in dist.iter().enumerate() {
            if i != s && d > 0 {
                reachable += 1;
                dist_sum += d;
            }
        }
        if reachable > 0 && dist_sum > 0 && n > 1 {
            #[allow(clippy::cast_precision_loss)]
            {
                closeness[s] =
                    (reachable as f64 / dist_sum as f64) * (reachable as f64 / (n - 1) as f64);
            }
        }
        let mut delta = vec![0.0_f64; n];
        while let Some(w) = stack.pop() {
            for &v in &preds[w] {
                if sigma[w] > 0.0 {
                    delta[v] += (sigma[v] / sigma[w]) * (1.0 + delta[w]);
                }
            }
            if w != s {
                betweenness[w] += delta[w];
            }
        }
    }
    // Undirected graph: divide Brandes accumulator by 2.
    for b in &mut betweenness {
        *b *= 0.5;
    }
    (betweenness, closeness)
}

#[allow(clippy::cast_precision_loss)]
fn compute_pagerank(adj: &[BTreeMap<usize, f64>], damping: f64, max_iter: usize) -> Vec<f64> {
    let n = adj.len();
    if n == 0 {
        return Vec::new();
    }
    let mut pr = vec![1.0 / n as f64; n];
    let strengths: Vec<f64> = adj.iter().map(|m| m.values().sum::<f64>()).collect();
    for _ in 0..max_iter {
        let dangling: f64 = (0..n).filter(|&i| strengths[i] == 0.0).map(|i| pr[i]).sum();
        let base = (1.0 - damping + damping * dangling) / n as f64;
        let mut next = vec![base; n];
        for u in 0..n {
            if strengths[u] <= 0.0 {
                continue;
            }
            for (&v, &w) in &adj[u] {
                next[v] += damping * pr[u] * (w / strengths[u]);
            }
        }
        let diff: f64 = pr.iter().zip(&next).map(|(a, b)| (a - b).abs()).sum();
        pr = next;
        if diff < 1e-10 {
            break;
        }
    }
    pr
}

#[allow(clippy::cast_precision_loss)]
fn compute_hits_and_salsa(
    adj: &[BTreeMap<usize, f64>],
    max_iter: usize,
) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let n = adj.len();
    if n == 0 {
        return (Vec::new(), Vec::new(), Vec::new());
    }
    let mut hub = vec![1.0 / (n as f64).sqrt(); n];
    let mut auth = vec![1.0 / (n as f64).sqrt(); n];
    for _ in 0..max_iter {
        let mut next_auth = vec![0.0_f64; n];
        for u in 0..n {
            for (&v, &w) in &adj[u] {
                next_auth[v] += w * hub[u];
            }
        }
        let auth_norm = next_auth.iter().map(|x| x * x).sum::<f64>().sqrt();
        if auth_norm > 0.0 {
            for x in &mut next_auth {
                *x /= auth_norm;
            }
        }
        let mut next_hub = vec![0.0_f64; n];
        for u in 0..n {
            for (&v, &w) in &adj[u] {
                next_hub[u] += w * next_auth[v];
            }
        }
        let hub_norm = next_hub.iter().map(|x| x * x).sum::<f64>().sqrt();
        if hub_norm > 0.0 {
            for x in &mut next_hub {
                *x /= hub_norm;
            }
        }
        let diff: f64 = auth
            .iter()
            .zip(&next_auth)
            .map(|(a, b)| (a - b).abs())
            .sum();
        auth = next_auth;
        hub = next_hub;
        if diff < 1e-10 {
            break;
        }
    }
    // SALSA stationary authority distribution on undirected graph is proportional to weighted degree.
    let total_w: f64 = adj.iter().map(|m| m.values().sum::<f64>()).sum();
    let salsa = adj
        .iter()
        .map(|m| {
            if total_w > 0.0 {
                m.values().sum::<f64>() / total_w
            } else {
                0.0
            }
        })
        .collect();
    (hub, auth, salsa)
}

#[allow(clippy::cast_precision_loss)]
fn burt_brokerage(adj: &[BTreeMap<usize, f64>]) -> (Vec<f64>, Vec<f64>) {
    let n = adj.len();
    let strengths: Vec<f64> = adj.iter().map(|m| m.values().sum::<f64>()).collect();
    let mut constraint = vec![0.0_f64; n];
    let mut eff_size = vec![0.0_f64; n];
    for i in 0..n {
        if strengths[i] <= 0.0 {
            continue;
        }
        let mut c_sum = 0.0_f64;
        let mut redundancy = 0.0_f64;
        for (&j, &w_ij) in &adj[i] {
            let p_ij = w_ij / strengths[i];
            let mut indirect = 0.0_f64;
            for (&q, &w_iq) in &adj[i] {
                if q == j || strengths[q] <= 0.0 {
                    continue;
                }
                if let Some(&w_qj) = adj[q].get(&j) {
                    let share_iq = w_iq / strengths[i];
                    let share_qj = w_qj / strengths[q];
                    indirect += share_iq * share_qj;
                    redundancy += share_iq
                        * (w_qj / adj[q].values().copied().fold(0.0_f64, f64::max).max(1e-12));
                }
            }
            let c_ij = p_ij + indirect;
            c_sum += c_ij * c_ij;
        }
        constraint[i] = c_sum;
        eff_size[i] = (adj[i].len() as f64 - redundancy).max(0.0);
    }
    (constraint, eff_size)
}

/// Compute exact deterministic centralities, `PageRank`, HITS, SALSA and Burt brokerage.
#[must_use]
pub fn node_centralities(
    nodes: &[String],
    edges: &[UndirectedEdge],
    damping: f64,
    max_iter: usize,
) -> Vec<NodeCentrality> {
    let (ordered, _, adj) = build_adj(nodes, edges);
    let (betweenness, closeness) = brandes_and_closeness(&adj);
    let pr = compute_pagerank(&adj, damping, max_iter);
    let (hub, auth, salsa) = compute_hits_and_salsa(&adj, max_iter);
    let (constraint, eff_size) = burt_brokerage(&adj);
    ordered
        .into_iter()
        .enumerate()
        .map(|(i, id)| NodeCentrality {
            id,
            degree: adj[i].len(),
            strength: adj[i].values().sum(),
            betweenness: betweenness[i],
            closeness: closeness[i],
            pagerank: pr[i],
            hub: hub[i],
            authority: auth[i],
            salsa_authority: salsa[i],
            burt_constraint: constraint[i],
            effective_size: eff_size[i],
        })
        .collect()
}

/// Compute weighted Newman–Girvan modularity $Q$ for a given community vector.
#[must_use]
pub fn compute_modularity(adj: &[BTreeMap<usize, f64>], comm: &[usize]) -> f64 {
    let two_m: f64 = adj.iter().map(|m| m.values().sum::<f64>()).sum();
    if two_m <= 0.0 {
        return 0.0;
    }
    let strengths: Vec<f64> = adj.iter().map(|m| m.values().sum::<f64>()).collect();
    let mut q = 0.0_f64;
    for i in 0..adj.len() {
        for j in 0..adj.len() {
            if comm[i] != comm[j] {
                continue;
            }
            let a_ij = adj[i].get(&j).copied().unwrap_or(0.0);
            q += a_ij - (strengths[i] * strengths[j]) / two_m;
        }
    }
    q / two_m
}

/// Deterministic greedy modularity community detection (Louvain-style Phase 1).
#[must_use]
pub fn detect_communities(nodes: &[String], edges: &[UndirectedEdge]) -> CommunityPartition {
    let (ordered, _, adj) = build_adj(nodes, edges);
    let n = ordered.len();
    let mut comm: Vec<usize> = (0..n).collect();
    let two_m: f64 = adj.iter().map(|m| m.values().sum::<f64>()).sum();
    let strengths: Vec<f64> = adj.iter().map(|m| m.values().sum::<f64>()).collect();

    if two_m > 0.0 {
        for _ in 0..20 {
            let mut changed = false;
            for u in 0..n {
                let current_c = comm[u];
                let mut nbr_weights = BTreeMap::<usize, f64>::new();
                for (&v, &w) in &adj[u] {
                    *nbr_weights.entry(comm[v]).or_default() += w;
                }
                let mut best_c = current_c;
                let mut best_gain = 0.0_f64;
                let mut comm_tot = BTreeMap::<usize, f64>::new();
                for (node, &c) in comm.iter().enumerate() {
                    if node != u {
                        *comm_tot.entry(c).or_default() += strengths[node];
                    }
                }
                let w_curr = nbr_weights.get(&current_c).copied().unwrap_or(0.0);
                let tot_curr = comm_tot.get(&current_c).copied().unwrap_or(0.0);
                let curr_score = w_curr - strengths[u] * tot_curr / two_m;
                for (&cand_c, &w_cand) in &nbr_weights {
                    if cand_c == current_c {
                        continue;
                    }
                    let tot_cand = comm_tot.get(&cand_c).copied().unwrap_or(0.0);
                    let gain = (w_cand - strengths[u] * tot_cand / two_m) - curr_score;
                    if gain > best_gain + 1e-12
                        || ((gain - best_gain).abs() <= 1e-12 && cand_c < best_c && gain > 1e-12)
                    {
                        best_gain = gain;
                        best_c = cand_c;
                    }
                }
                if best_c != current_c {
                    comm[u] = best_c;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
    }

    let mut remap = BTreeMap::<usize, usize>::new();
    let mut normalized = Vec::with_capacity(n);
    for c in comm {
        let next_id = remap.len();
        let assigned = *remap.entry(c).or_insert(next_id);
        normalized.push(assigned);
    }
    let modularity = compute_modularity(&adj, &normalized);
    let assignments = ordered
        .into_iter()
        .zip(normalized)
        .collect::<BTreeMap<_, _>>();
    CommunityPartition {
        community_count: remap.len(),
        modularity,
        assignments,
    }
}

/// Deterministic Leiden-style community detection (resolution-parameterized local moving
/// followed by connected-component refinement so every returned community is internally connected).
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn detect_communities_leiden(
    nodes: &[String],
    edges: &[UndirectedEdge],
    resolution: f64,
    max_iter: usize,
) -> CommunityPartition {
    let (ordered, _, adj) = build_adj(nodes, edges);
    let n = ordered.len();
    if n == 0 {
        return CommunityPartition {
            community_count: 0,
            modularity: 0.0,
            assignments: BTreeMap::new(),
        };
    }
    let gamma = if resolution.is_finite() && resolution > 0.0 {
        resolution
    } else {
        1.0
    };
    let strength: Vec<f64> = adj.iter().map(|nbrs| nbrs.values().sum()).collect();
    let two_m: f64 = strength.iter().sum();
    let mut comm: Vec<usize> = (0..n).collect();
    let mut comm_tot = strength.clone();

    if two_m > 0.0 {
        for _ in 0..max_iter.max(1) {
            let mut moved = false;
            for u in 0..n {
                let c_old = comm[u];
                let k_u = strength[u];
                comm_tot[c_old] -= k_u;

                let mut weight_to = BTreeMap::<usize, f64>::new();
                for (&v, &w) in &adj[u] {
                    if v != u {
                        *weight_to.entry(comm[v]).or_default() += w;
                    }
                }
                let k_old = weight_to.get(&c_old).copied().unwrap_or(0.0);
                let mut best_c = c_old;
                let mut best_gain = k_old - gamma * k_u * comm_tot[c_old] / two_m;

                for (&c_new, &k_in) in &weight_to {
                    let gain = k_in - gamma * k_u * comm_tot[c_new] / two_m;
                    if gain > best_gain + 1e-12
                        || ((gain - best_gain).abs() <= 1e-12 && c_new < best_c)
                    {
                        best_gain = gain;
                        best_c = c_new;
                    }
                }
                comm[u] = best_c;
                comm_tot[best_c] += k_u;
                if best_c != c_old {
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
    }

    // Leiden refinement: split any disconnected community into its connected sub-components.
    let mut visited = vec![false; n];
    let mut refined = vec![0_usize; n];
    let mut next_cid = 0_usize;
    for start in 0..n {
        if visited[start] {
            continue;
        }
        let target_c = comm[start];
        let mut q = VecDeque::from([start]);
        visited[start] = true;
        while let Some(u) = q.pop_front() {
            refined[u] = next_cid;
            for &v in adj[u].keys() {
                if !visited[v] && comm[v] == target_c {
                    visited[v] = true;
                    q.push_back(v);
                }
            }
        }
        next_cid += 1;
    }

    let modularity = compute_modularity(&adj, &refined);
    let assignments = ordered.into_iter().zip(refined).collect::<BTreeMap<_, _>>();
    CommunityPartition {
        community_count: next_cid,
        modularity,
        assignments,
    }
}

/// Extract the induced ego network around `center` within `radius` hops.
#[must_use]
pub fn ego_network(
    nodes: &[String],
    edges: &[UndirectedEdge],
    center: &str,
    radius: usize,
) -> EgoNetwork {
    let (ordered, idx, adj) = build_adj(nodes, edges);
    let Some(&start) = idx.get(center) else {
        return EgoNetwork {
            center: center.to_owned(),
            radius,
            nodes: Vec::new(),
            edges: Vec::new(),
        };
    };
    let mut dist = BTreeMap::<usize, usize>::from([(start, 0)]);
    let mut q = VecDeque::from([start]);
    while let Some(u) = q.pop_front() {
        let d = dist[&u];
        if d >= radius {
            continue;
        }
        for &v in adj[u].keys() {
            if let std::collections::btree_map::Entry::Vacant(e) = dist.entry(v) {
                e.insert(d + 1);
                q.push_back(v);
            }
        }
    }
    let kept: BTreeSet<String> = dist.keys().map(|&i| ordered[i].clone()).collect();
    let induced = edges
        .iter()
        .filter(|e| kept.contains(&e.a) && kept.contains(&e.b))
        .cloned()
        .collect();
    EgoNetwork {
        center: center.to_owned(),
        radius,
        nodes: kept.into_iter().collect(),
        edges: induced,
    }
}
