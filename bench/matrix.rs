fn make(n: usize, seed: usize) -> Vec<Vec<f64>> {
    (0..n).map(|i| (0..n).map(|j| ((i * j + seed) % 10) as f64 + 0.5).collect()).collect()
}
fn multiply(a: &Vec<Vec<f64>>, b: &Vec<Vec<f64>>, n: usize) -> Vec<Vec<f64>> {
    let mut c = vec![];
    for i in 0..n {
        let mut row = vec![0.0; n];
        let line = &a[i];
        for k in 0..n {
            let x = line[k];
            let other = &b[k];
            for j in 0..n { row[j] += x * other[j]; }
        }
        c.push(row);
    }
    c
}
fn main() {
    let n = std::hint::black_box(700);
    let c = multiply(&make(n, 1), &make(n, 2), n);
    let mut total = 0.0;
    for row in &c { total += row.iter().sum::<f64>(); }
    println!("{}", total);
}
