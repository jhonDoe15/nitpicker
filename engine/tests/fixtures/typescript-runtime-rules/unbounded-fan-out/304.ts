const LIMIT = 8;
const pending = [];
for (const url of urls) {
  pending.push(fetch(url));
  if (pending.length >= LIMIT) {
    await Promise.all(pending);
    pending.length = 0;
  }
}
await Promise.all(pending);
