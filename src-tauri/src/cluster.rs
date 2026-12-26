use crate::db::ClusterFaceRow;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};

pub fn l2_normalize(vec: &mut [f32]) {
    let norm = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > 1e-8 {
        for v in vec.iter_mut() {
            *v /= norm;
        }
    }
}

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return -1.0;
    }
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

pub struct ClusteringOutput {
    pub assigned_to_existing: Vec<(i64, i64)>, // (face_id, person_id)
    pub new_clusters: Vec<Vec<(i64, f32)>>,    // each cluster: Vec<(face_id, det_score)>
}

fn mean_centroid(vectors: &[&[f32]]) -> Vec<f32> {
    if vectors.is_empty() {
        return Vec::new();
    }
    let dim = vectors[0].len();
    let mut sum = vec![0.0f32; dim];
    for v in vectors {
        if v.len() == dim {
            for (i, &val) in v.iter().enumerate() {
                sum[i] += val;
            }
        }
    }
    l2_normalize(&mut sum);
    sum
}

struct XorShift64(u64);
impl XorShift64 {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn shuffle<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = (self.next_u64() as usize) % (i + 1);
            slice.swap(i, j);
        }
    }
}

/// Clusters faces with Chinese Whispers over a cosine-similarity threshold graph.
/// When `preserve_named_only` is true, existing user-named people stay anchored via centroids
/// while all unnamed/unassigned faces (except explicitly ignored ones) are freshly clustered.
pub fn cluster_faces(
    faces: &[ClusterFaceRow],
    exclusions: &HashSet<(i64, i64)>,
    threshold: f32,
    preserve_named_only: bool,
) -> ClusteringOutput {
    let mut anchor_vectors: HashMap<i64, Vec<&[f32]>> = HashMap::new();
    let mut pool: Vec<&ClusterFaceRow> = Vec::new();

    for f in faces {
        if f.is_ignored || f.embedding.is_empty() {
            continue;
        }
        let is_anchor = match f.current_person_id {
            Some(_) if preserve_named_only => f.current_person_named,
            Some(_) => true,
            None => false,
        };
        if is_anchor {
            if let Some(pid) = f.current_person_id {
                anchor_vectors.entry(pid).or_default().push(f.embedding.as_slice());
            }
        } else {
            pool.push(f);
        }
    }

    let centroids: Vec<(i64, Vec<f32>)> = anchor_vectors
        .into_iter()
        .map(|(pid, vecs)| (pid, mean_centroid(&vecs)))
        .filter(|(_, c)| !c.is_empty())
        .collect();

    let mut assigned_to_existing = Vec::new();
    let mut remaining: Vec<&ClusterFaceRow> = Vec::new();

    for f in pool {
        let mut best: Option<(i64, f32)> = None;
        for (pid, centroid) in &centroids {
            if exclusions.contains(&(f.face_id, *pid)) {
                continue;
            }
            let sim = cosine_similarity(&f.embedding, centroid);
            if sim >= threshold && best.map(|b| sim > b.1).unwrap_or(true) {
                best = Some((*pid, sim));
            }
        }
        if let Some((pid, _)) = best {
            assigned_to_existing.push((f.face_id, pid));
        } else {
            remaining.push(f);
        }
    }

    if remaining.is_empty() {
        return ClusteringOutput {
            assigned_to_existing,
            new_clusters: Vec::new(),
        };
    }

    // Build weighted adjacency list in parallel (symmetric cosine graph)
    let n = remaining.len();
    let adj: Vec<Vec<(usize, f32)>> = (0..n)
        .into_par_iter()
        .map(|i| {
            let vi = &remaining[i].embedding;
            let mut neighbors = Vec::new();
            for j in 0..n {
                if i == j {
                    continue;
                }
                let sim = cosine_similarity(vi, &remaining[j].embedding);
                if sim >= threshold {
                    neighbors.push((j, sim));
                }
            }
            neighbors
        })
        .collect();

    // Chinese Whispers label propagation (deterministic seeded shuffle)
    let mut labels: Vec<usize> = (0..n).collect();
    let mut order: Vec<usize> = (0..n).collect();
    let mut rng = XorShift64(0x9E37_79B9_7F4A_7C15);

    for _iter in 0..16 {
        rng.shuffle(&mut order);
        let mut changed = 0usize;
        for &i in &order {
            if adj[i].is_empty() {
                continue;
            }
            let mut weights: HashMap<usize, f32> = HashMap::new();
            for &(j, w) in &adj[i] {
                *weights.entry(labels[j]).or_insert(0.0) += w;
            }
            let best_label = weights
                .into_iter()
                .max_by(|a, b| {
                    a.1.partial_cmp(&b.1)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| b.0.cmp(&a.0))
                })
                .map(|(lbl, _)| lbl)
                .unwrap_or(labels[i]);
            if best_label != labels[i] {
                labels[i] = best_label;
                changed += 1;
            }
        }
        if changed == 0 {
            break;
        }
    }

    let mut groups: HashMap<usize, Vec<(i64, f32)>> = HashMap::new();
    for (idx, lbl) in labels.into_iter().enumerate() {
        groups
            .entry(lbl)
            .or_default()
            .push((remaining[idx].face_id, remaining[idx].det_score));
    }

    let mut new_clusters: Vec<Vec<(i64, f32)>> = groups.into_values().collect();
    new_clusters.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a[0].0.cmp(&b[0].0)));

    ClusteringOutput {
        assigned_to_existing,
        new_clusters,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_face(id: i64, vec: Vec<f32>, person_id: Option<i64>, named: bool, ignored: bool) -> ClusterFaceRow {
        let mut embedding = vec;
        l2_normalize(&mut embedding);
        ClusterFaceRow {
            face_id: id,
            embedding,
            det_score: 0.9,
            current_person_id: person_id,
            current_person_named: named,
            is_ignored: ignored,
        }
    }

    #[test]
    fn clusters_similar_faces_and_separates_distinct() {
        let faces = vec![
            mk_face(1, vec![1.0, 0.02, 0.0], None, false, false),
            mk_face(2, vec![0.98, 0.05, 0.0], None, false, false),
            mk_face(3, vec![0.0, 1.0, 0.01], None, false, false),
            mk_face(4, vec![0.02, 0.99, 0.0], None, false, false),
        ];
        let out = cluster_faces(&faces, &HashSet::new(), 0.7, true);
        assert!(out.assigned_to_existing.is_empty());
        assert_eq!(out.new_clusters.len(), 2);
        assert_eq!(out.new_clusters[0].len(), 2);
        assert_eq!(out.new_clusters[1].len(), 2);
    }

    #[test]
    fn respects_named_anchor_and_exclusion() {
        let faces = vec![
            mk_face(1, vec![1.0, 0.0, 0.0], Some(10), true, false),
            mk_face(2, vec![0.99, 0.05, 0.0], None, false, false),
            mk_face(3, vec![0.99, 0.06, 0.0], None, false, false),
        ];
        let mut excl = HashSet::new();
        excl.insert((3, 10));
        let out = cluster_faces(&faces, &excl, 0.7, true);
        assert_eq!(out.assigned_to_existing, vec![(2, 10)]);
        assert_eq!(out.new_clusters.len(), 1);
        assert_eq!(out.new_clusters[0][0].0, 3);
    }

    #[test]
    fn skips_ignored_faces() {
        let faces = vec![
            mk_face(1, vec![1.0, 0.0, 0.0], None, false, true),
            mk_face(2, vec![1.0, 0.0, 0.0], None, false, false),
        ];
        let out = cluster_faces(&faces, &HashSet::new(), 0.7, true);
        assert_eq!(out.new_clusters.len(), 1);
        assert_eq!(out.new_clusters[0].len(), 1);
        assert_eq!(out.new_clusters[0][0].0, 2);
    }
}
