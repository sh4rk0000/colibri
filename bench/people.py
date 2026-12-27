class Person:
    def __init__(self, name, age, points): self.name, self.age, self.points = name, age, points
def turn(people, limit):
    adults = [p for p in people if p.age >= 18 and p.points < limit]
    adults.sort(key=lambda p: p.points)
    place = 0
    for p in adults:
        place += 1
        p.points += place % 10 * 0.5
    total = 0.0
    oldest = adults[0]
    for p in adults:
        total += p.points
        if p.age > oldest.age or p.age == oldest.age and p.points > oldest.points: oldest = p
    return f"{oldest.name} {len(adults)} {round(total / len(adults), 3):.15g}"
people = []
seed = 42
for i in range(1, 300001):
    seed = (seed * 1103515245 + 12345) % 2147483648
    people.append(Person(f"p{i}", seed // 65536 % 90, seed // 1024 % 100000 / 10))
for i in range(1, 11): print(turn(people, 1000 * i))
