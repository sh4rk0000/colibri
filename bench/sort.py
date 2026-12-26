seed = 7
list = []
for _ in range(5000000):
    seed = (seed * 1103515245 + 12345) % 2147483648
    list.append(seed)
list.sort()
check = 0
for i, x in enumerate(list): check = (check * 31 + x + i) % 1000000007
print(check)
