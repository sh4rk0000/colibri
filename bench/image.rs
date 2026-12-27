use std::cmp::{max, min};
fn picture(width: usize, height: usize) -> Vec<Vec<i64>> {
    let mut lines = Vec::new();
    for y in 0..height {
        let mut line = Vec::new();
        for x in 0..width { line.push(((x * y + x * 7 + y * 13) % 256) as i64); }
        lines.push(line);
    }
    lines
}
fn blur(image: &Vec<Vec<i64>>) -> Vec<Vec<i64>> {
    let height = image.len();
    let width = image[0].len();
    let mut result = Vec::new();
    for y in 0..height {
        let mut line = Vec::new();
        for x in 0..width {
            let (mut total, mut count) = (0, 0);
            for j in max(y as i64 - 1, 0) as usize..=min(y + 1, height - 1) {
                for i in max(x as i64 - 1, 0) as usize..=min(x + 1, width - 1) {
                    total += image[j][i];
                    count += 1;
                }
            }
            line.push(total / count);
        }
        result.push(line);
    }
    result
}
fn bright(image: &Vec<Vec<i64>>) -> i64 {
    let mut count = 0;
    for line in image { for p in line { if *p > 127 { count += 1; } } }
    count
}
fn main() {
    let mut image = picture(std::hint::black_box(1200), std::hint::black_box(800));
    for _ in 0..10 {
        image = blur(&image);
        println!("{}", bright(&image));
    }
}
