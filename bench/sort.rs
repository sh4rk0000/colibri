fn main() {
    let mut seed: i64 = std::hint::black_box(7);
    let mut list = vec![];
    for _ in 0..5000000 { seed = (seed * 1103515245 + 12345) % 2147483648; list.push(seed); }
    list.sort();
    let mut check = 0;
    for (i, x) in list.iter().enumerate() { check = (check * 31 + x + i as i64) % 1000000007; }
    println!("{}", check);
}
