let out = [];
const reset = () => { out = []; };
for (const x of xs) {
  out = [...out, x];
}