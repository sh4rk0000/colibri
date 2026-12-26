fn main() {
    let n: usize = std::hint::black_box(20000000);
    let mut prime = vec![true; n + 1];
    prime[0] = false; prime[1] = false;
    let mut i = 2;
    while i * i <= n {
        if prime[i] { let mut j = i * i; while j <= n { prime[j] = false; j += i; } }
        i += 1;
    }
    println!("{}", prime.iter().filter(|p| **p).count());
}
