count = {}
seed = 42
for _ in range(5000000):
    seed = (seed * 1103515245 + 12345) % 2147483648
    word = f"w{seed // 65536 % 50000}"
    count[word] = count.get(word, 0) + 1
words = list(count.keys())
words.sort()
text = ""
for w in words: text += w + "=" + str(count[w]) + ";"
print(len(words), len(text), words[0], words[-1])
