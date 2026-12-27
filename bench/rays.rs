#[derive(Clone, Copy)]
struct Vec3 { x: f64, y: f64, z: f64 }
fn v(x: f64, y: f64, z: f64) -> Vec3 { Vec3 { x, y, z } }
impl Vec3 {
    fn plus(self, b: Vec3) -> Vec3 { v(self.x + b.x, self.y + b.y, self.z + b.z) }
    fn minus(self, b: Vec3) -> Vec3 { v(self.x - b.x, self.y - b.y, self.z - b.z) }
    fn times(self, k: f64) -> Vec3 { v(self.x * k, self.y * k, self.z * k) }
    fn dot(self, b: Vec3) -> f64 { self.x * b.x + self.y * b.y + self.z * b.z }
    fn unit(self) -> Vec3 { self.times(1.0 / self.dot(self).sqrt()) }
    fn bounce(self, n: Vec3) -> Vec3 { self.minus(n.times(2.0 * self.dot(n))) }
}
struct Ball { at: Vec3, radius: f64, color: Vec3, shine: f64 }
fn hit(ball: &Ball, from: Vec3, way: Vec3) -> f64 {
    let to = from.minus(ball.at);
    let b = to.dot(way);
    let c = to.dot(to) - ball.radius * ball.radius;
    let d = b * b - c;
    if d < 0.0 { -1.0 } else { 0.0 - b - d.sqrt() }
}
fn trace(balls: &[Ball], from: Vec3, way: Vec3, depth: i64) -> Vec3 {
    let mut near = 1000000.0;
    let mut best = &balls[0];
    for b in balls {
        let t = hit(b, from, way);
        if t > 0.001 && t < near {
            near = t;
            best = b;
        }
    }
    if near == 1000000.0 {
        let t = 0.5 * (way.y + 1.0);
        return v(1.0, 1.0, 1.0).times(1.0 - t).plus(v(0.5, 0.7, 1.0).times(t));
    }
    let p = from.plus(way.times(near));
    let n = p.minus(best.at).unit();
    let light = n.dot(v(0.6, 0.7, -0.4)).max(0.1);
    let own = best.color.times(light);
    if best.shine == 0.0 || depth == 0 {
        return own;
    }
    let more = trace(balls, p, way.bounce(n), depth - 1);
    own.times(1.0 - best.shine).plus(more.times(best.shine))
}
fn picture(size: i64) -> Vec3 {
    let ball = |at, radius, color, shine| Ball { at, radius, color, shine };
    let balls = vec![
        ball(v(0.0, -100.5, 5.0), 100.0, v(0.8, 0.8, 0.2), 0.1),
        ball(v(0.0, 0.0, 5.0), 1.0, v(0.9, 0.2, 0.2), 0.3),
        ball(v(-2.0, 0.0, 6.0), 1.0, v(0.2, 0.9, 0.2), 0.6),
        ball(v(2.0, 0.0, 4.0), 1.0, v(0.2, 0.2, 0.9), 0.5),
        ball(v(0.5, 1.5, 4.0), 0.4, v(1.0, 1.0, 1.0), 0.9),
    ];
    let (mut total, from) = (v(0.0, 0.0, 0.0), v(0.0, 0.5, -2.0));
    for y in 0..size {
        for x in 0..size {
            let way = v(x as f64 / size as f64 - 0.5, 0.5 - y as f64 / size as f64, 1.0).unit();
            total = total.plus(trace(&balls, from, way, 4));
        }
    }
    total
}
fn main() {
    let mut c = v(0.0, 0.0, 0.0);
    for _ in 0..6 { c = picture(std::hint::black_box(700)); }
    let r = |x: f64| (x * 1000.0).round() / 1000.0;
    println!("{} {} {}", r(c.x), r(c.y), r(c.z));
}
