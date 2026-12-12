let [out] = [[]];
for (const x of xs) {
  xs.map(() => { out = [...out, x]; });
}