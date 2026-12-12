let out: readonly unknown[] = [];
for (const x of xs) {
  out = [...out, x];
  out.length = 0;
  out[0] = 1;
}
out.extra = 1;