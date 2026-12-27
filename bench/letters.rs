fn calculate(text: &str) -> i64 {
    let (mut total, mut product, mut n) = (0i64, 1i64, 0i64);
    for c in text.chars().chain("+".chars()) {
        if let Some(d) = c.to_digit(10) {
            n = n * 10 + d as i64;
        } else {
            product = (product * n).rem_euclid(1000003);
            n = 0;
            if c != '*' {
                total += product;
                product = if c == '+' { 1 } else { -1 };
            }
        }
    }
    total
}
fn main() {
    let mut parts: Vec<String> = Vec::new();
    let mut seed: i64 = std::hint::black_box(42);
    for _ in 0..2000000 {
        seed = (seed * 1103515245 + 12345) % 2147483648;
        parts.push(format!("{}", seed / 65536 % 1000));
        let sign = seed / 1024 % 3;
        parts.push(if sign == 0 { "+" } else if sign == 1 { "-" } else { "*" }.to_string());
    }
    parts.push("1".to_string());
    let text = parts.join("");
    let mut digits = 0;
    for c in text.chars() { if "0123456789".contains(c) { digits += 1; } }
    println!("{} {}", text.chars().count(), digits);
    for _ in 0..5 { println!("{}", calculate(&text)); }
}
