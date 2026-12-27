use std::collections::HashMap;
fn main() {
    let mut known: HashMap<i64, i64> = HashMap::new();
    known.insert(1, 1);
    let mut best = 1;
    for start in 2..=std::hint::black_box(1000000i64) {
        let mut n = start;
        let mut steps = 0;
        while !known.contains_key(&n) {
            if n % 2 == 0 { n = n / 2; } else { n = 3 * n + 1; }
            steps += 1;
        }
        known.insert(start, known[&n] + steps);
        if known[&start] > known[&best] { best = start; }
    }
    println!("{} {} {}", best, known[&best], known.len());
}
