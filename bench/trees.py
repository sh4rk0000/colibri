class Node:
    __slots__ = ("kids",)
    def __init__(self): self.kids = []
def make(depth):
    n = Node()
    if depth > 0: n.kids = [make(depth - 1), make(depth - 1)]
    return n
def count(n):
    total = 1
    for k in n.kids: total += count(k)
    return total
keep = make(18)
total = 0
for _ in range(60): total += count(make(16))
print(total, count(keep))
