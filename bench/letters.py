def calculate(text):
    total, product, n = 0, 1, 0
    for c in text + "+":
        if "0" <= c <= "9": n = n * 10 + int(c)
        else:
            product = product * n % 1000003
            n = 0
            if c != "*":
                total += product
                product = 1 if c == "+" else -1
    return total

parts = []
seed = 42
for _ in range(2000000):
    seed = (seed * 1103515245 + 12345) % 2147483648
    parts.append(str(seed // 65536 % 1000))
    sign = seed // 1024 % 3
    parts.append("+" if sign == 0 else "-" if sign == 1 else "*")
parts.append("1")
text = "".join(parts)
digits = 0
for c in text:
    if c in "0123456789": digits += 1
print(len(text), digits)
for _ in range(5): print(calculate(text))
