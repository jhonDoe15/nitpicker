let out = [];
for (const x of xs) {
  out = [...out, x];
  out = out.filter(keep);
}