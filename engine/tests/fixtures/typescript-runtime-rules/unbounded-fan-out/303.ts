let pending = [];
for (const url of urls) {
  pending.push(fetch(url));
  if (pending.length === 8) {
    await Promise.all(pending);
    pending = [];
  }
}
await Promise.all(pending);
