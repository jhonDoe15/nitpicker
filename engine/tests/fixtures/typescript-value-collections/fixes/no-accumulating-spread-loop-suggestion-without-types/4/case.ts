let out = {};
for (const x of xs) {
  out = { ...out, [x.id]: 1 };
}