use std::collections::HashMap;
fn main() {
    let mut count: HashMap<String, i64> = HashMap::new();
    let mut seed: i64 = std::hint::black_box(42);
    for _ in 0..5000000 {
        seed = (seed * 1103515245 + 12345) % 2147483648;
        let word = format!("w{}", seed / 65536 % 50000);
        *count.entry(word).or_insert(0) += 1;
    }
    let mut words: Vec<String> = count.keys().cloned().collect();
    words.sort();
    let mut text = String::new();
    for w in &words { text += &format!("{}={};", w, count[w]); }
    println!("{} {} {} {}", words.len(), text.chars().count(), words[0], words[words.len() - 1]);
}
