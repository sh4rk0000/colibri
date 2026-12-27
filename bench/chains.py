known = {1: 1}
best = 1
for start in range(2, 1000001):
    n = start
    steps = 0
    while n not in known:
        if n % 2 == 0: n = n // 2
        else: n = 3 * n + 1
        steps += 1
    known[start] = known[n] + steps
    if known[start] > known[best]: best = start
print(best, known[best], len(known))
