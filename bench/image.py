def picture(width, height):
    lines = []
    for y in range(height):
        line = []
        for x in range(width): line.append((x * y + x * 7 + y * 13) % 256)
        lines.append(line)
    return lines
def blur(image):
    height = len(image)
    width = len(image[0])
    result = []
    for y in range(height):
        line = []
        for x in range(width):
            total = count = 0
            for j in range(max(y - 1, 0), min(y + 1, height - 1) + 1):
                for i in range(max(x - 1, 0), min(x + 1, width - 1) + 1):
                    total += image[j][i]
                    count += 1
            line.append(total // count)
        result.append(line)
    return result
def bright(image):
    count = 0
    for line in image:
        for p in line:
            if p > 127: count += 1
    return count
image = picture(1200, 800)
for _ in range(10):
    image = blur(image)
    print(bright(image))
