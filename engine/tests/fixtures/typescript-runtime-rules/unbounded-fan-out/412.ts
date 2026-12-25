let pending = [];
const most = urls.length;
for (const url of urls) {
  pending.push(fetch(url));
  if (pending.length >= size) {
    rows.push(...(await Promise.all(pending))); pending = [];
  }
}
await Promise.all(pending);
