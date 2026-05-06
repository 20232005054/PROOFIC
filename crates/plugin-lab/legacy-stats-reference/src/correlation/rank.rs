pub fn rank_average_ties(v: &[f64]) -> Vec<f64> {
    let n = v.len();
    if n == 0 {
        return Vec::new();
    }

    let mut pairs: Vec<(f64, usize)> = v.iter().copied().enumerate().map(|(i, x)| (x, i)).collect();
    pairs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

    let mut ranks = vec![0.0_f64; n];
    let mut i = 0;
    while i < n {
        let value = pairs[i].0;
        let mut j = i + 1;
        while j < n && pairs[j].0 == value {
            j += 1;
        }

        let start_rank = (i + 1) as f64;
        let end_rank = j as f64;
        let avg_rank = (start_rank + end_rank) / 2.0;

        for k in i..j {
            ranks[pairs[k].1] = avg_rank;
        }

        i = j;
    }

    ranks
}