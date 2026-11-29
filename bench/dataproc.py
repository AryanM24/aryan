xs = [float(i * 7919 % 1000) * 0.5 for i in range(2000000)]
big = [x for x in xs if x > 100.0]
scaled = [x * 2.0 for x in big]
s = sorted(scaled)
n = len(scaled)
total = 0.0
for x in scaled:
    total += x
mean = total / n
print(n)
print(int(total))
print(int(mean))
print(int(s[0]))
print(int(s[n // 2]))
print(int(s[n - 1]))
