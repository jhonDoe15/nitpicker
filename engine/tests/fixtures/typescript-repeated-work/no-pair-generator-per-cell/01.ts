const columns = [...right.keys()];
for (const i of left.keys()) { for (const j of columns) { table[i * width + j] = 0; } }