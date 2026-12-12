let out: number[] = [];
for (const x of xs) {
  out = [...out, x, ...out];
}