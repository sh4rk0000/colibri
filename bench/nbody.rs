struct Body { x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, mass: f64 }
fn b(x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, mass: f64) -> Body { Body { x, y, z, vx, vy, vz, mass } }
fn energy(bodies: &[Body]) -> f64 {
    let mut e = 0.0;
    for i in 0..bodies.len() {
        let b = &bodies[i];
        e += 0.5 * b.mass * (b.vx * b.vx + b.vy * b.vy + b.vz * b.vz);
        for j in i + 1..bodies.len() {
            let c = &bodies[j];
            let (dx, dy, dz) = (b.x - c.x, b.y - c.y, b.z - c.z);
            e -= b.mass * c.mass / (dx * dx + dy * dy + dz * dz).sqrt();
        }
    }
    e
}
fn advance(bodies: &mut [Body], dt: f64) {
    let n = bodies.len();
    for i in 0..n {
        let (l, r) = bodies.split_at_mut(i + 1);
        let b = &mut l[i];
        for c in r {
            let (dx, dy, dz) = (b.x - c.x, b.y - c.y, b.z - c.z);
            let d2 = dx * dx + dy * dy + dz * dz;
            let mag = dt / (d2 * d2.sqrt());
            b.vx -= dx * c.mass * mag; b.vy -= dy * c.mass * mag; b.vz -= dz * c.mass * mag;
            c.vx += dx * b.mass * mag; c.vy += dy * b.mass * mag; c.vz += dz * b.mass * mag;
        }
    }
    for b in bodies { b.x += dt * b.vx; b.y += dt * b.vy; b.z += dt * b.vz; }
}
fn main() {
    let mut bodies = vec![
        b(0., 0., 0., 0.001, 0.002, 0., 39.47),
        b(4.84, -1.16, -0.10, 0.60, 2.81, -0.02, 0.037),
        b(8.34, 4.12, -0.40, -1.01, 1.82, 0.008, 0.011),
        b(12.89, -15.11, -0.22, 1.08, 0.86, -0.01, 0.0017),
        b(15.37, -25.9, 0.179, 0.979, 0.594, -0.034, 0.002),
    ];
    for _ in 0..std::hint::black_box(5000000) { advance(&mut bodies, 0.01); }
    println!("{}", (energy(&bodies) * 1e9).round() / 1e9);
}
