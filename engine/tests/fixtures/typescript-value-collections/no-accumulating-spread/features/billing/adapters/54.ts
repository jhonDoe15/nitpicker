let out: readonly unknown[] = [];
for (const x of xs) {
  if (x) out = [...out, x];
  else out = [...out, 0];
}