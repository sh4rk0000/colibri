struct Node { kids: Vec<Node> }
fn make(depth: i64) -> Node {
    if depth > 0 { Node { kids: vec![make(depth - 1), make(depth - 1)] } } else { Node { kids: vec![] } }
}
fn count(n: &Node) -> i64 { let mut t = 1; for k in &n.kids { t += count(k); } t }
fn main() {
    let keep = make(18);
    let mut total = 0;
    for _ in 0..60 { total += count(&make(std::hint::black_box(16))); }
    println!("{} {}", total, count(&keep));
}
