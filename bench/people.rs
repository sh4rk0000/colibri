struct Person { name: String, age: i64, points: f64 }
fn turn(people: &mut Vec<Person>, limit: f64) -> String {
    let mut adults: Vec<&mut Person> = people.iter_mut().filter(|p| p.age >= 18 && p.points < limit).collect();
    adults.sort_by(|a, b| a.points.partial_cmp(&b.points).unwrap());
    let mut place = 0;
    for p in adults.iter_mut() {
        place += 1;
        p.points += (place % 10) as f64 * 0.5;
    }
    let mut total = 0.0;
    let mut oldest = &adults[0];
    for p in &adults {
        total += p.points;
        if p.age > oldest.age || p.age == oldest.age && p.points > oldest.points { oldest = p; }
    }
    format!("{} {} {}", oldest.name, adults.len(), (total / adults.len() as f64 * 1000.0).round() / 1000.0)
}
fn main() {
    let mut people = Vec::new();
    let mut seed: i64 = std::hint::black_box(42);
    for i in 1..=300000 {
        seed = (seed * 1103515245 + 12345) % 2147483648;
        people.push(Person { name: format!("p{i}"), age: seed / 65536 % 90, points: (seed / 1024 % 100000) as f64 / 10.0 });
    }
    for i in 1..=10 { println!("{}", turn(&mut people, 1000.0 * i as f64)); }
}
