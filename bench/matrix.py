def make(n, seed):
    return [[(i * j + seed) % 10 + 0.5 for j in range(n)] for i in range(n)]
def multiply(a, b, n):
    c = []
    for i in range(n):
        row = [0.0] * n
        line = a[i]
        for k in range(n):
            x = line[k]
            other = b[k]
            for j in range(n): row[j] += x * other[j]
        c.append(row)
    return c
n = 700
c = multiply(make(n, 1), make(n, 2), n)
total = 0
for row in c: total += sum(row)
print("%.15g" % total)
