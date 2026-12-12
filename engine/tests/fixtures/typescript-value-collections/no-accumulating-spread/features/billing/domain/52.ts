let out: readonly unknown[] = [];
for (const x of xs) {
  out = [...out, x];
}
for (const y of ys) {
  out = [...out, y];
}