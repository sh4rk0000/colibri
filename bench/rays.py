from math import sqrt
class Vec:
    __slots__ = ("x", "y", "z")
    def __init__(self, x=0.0, y=0.0, z=0.0): self.x, self.y, self.z = x, y, z
    def plus(self, b): return Vec(self.x + b.x, self.y + b.y, self.z + b.z)
    def minus(self, b): return Vec(self.x - b.x, self.y - b.y, self.z - b.z)
    def times(self, k): return Vec(self.x * k, self.y * k, self.z * k)
    def dot(self, b): return self.x * b.x + self.y * b.y + self.z * b.z
    def unit(self): return self.times(1 / sqrt(self.dot(self)))
    def bounce(self, n): return self.minus(n.times(2 * self.dot(n)))
class Ball:
    def __init__(self, at, radius, color, shine): self.at, self.radius, self.color, self.shine = at, radius, color, shine
def hit(ball, start, way):
    to = start.minus(ball.at)
    b = to.dot(way)
    c = to.dot(to) - ball.radius * ball.radius
    d = b * b - c
    return -1.0 if d < 0 else 0 - b - sqrt(d)
def trace(balls, start, way, depth):
    near = 1000000.0
    best = balls[0]
    for b in balls:
        t = hit(b, start, way)
        if t > 0.001 and t < near:
            near = t
            best = b
    if near == 1000000.0:
        t = 0.5 * (way.y + 1)
        return Vec(1, 1, 1).times(1 - t).plus(Vec(0.5, 0.7, 1.0).times(t))
    p = start.plus(way.times(near))
    n = p.minus(best.at).unit()
    light = max(n.dot(Vec(0.6, 0.7, -0.4)), 0.1)
    own = best.color.times(light)
    if best.shine == 0 or depth == 0:
        return own
    more = trace(balls, p, way.bounce(n), depth - 1)
    return own.times(1 - best.shine).plus(more.times(best.shine))
def picture(size):
    balls = [Ball(Vec(0, -100.5, 5), 100.0, Vec(0.8, 0.8, 0.2), 0.1), Ball(Vec(0, 0, 5), 1.0, Vec(0.9, 0.2, 0.2), 0.3), Ball(Vec(-2, 0, 6), 1.0, Vec(0.2, 0.9, 0.2), 0.6), Ball(Vec(2, 0, 4), 1.0, Vec(0.2, 0.2, 0.9), 0.5), Ball(Vec(0.5, 1.5, 4), 0.4, Vec(1, 1, 1), 0.9)]
    total = Vec()
    start = Vec(0, 0.5, -2)
    for y in range(size):
        for x in range(size):
            total = total.plus(trace(balls, start, Vec(x / size - 0.5, 0.5 - y / size, 1).unit(), 4))
    return total
for i in range(6):
    c = picture(700)
print(round(c.x, 3), round(c.y, 3), round(c.z, 3))
