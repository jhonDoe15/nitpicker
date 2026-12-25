let pending = [];
const most = urls.length;
for (const url of urls) {
  pending.push(fetch(url));
  if (pending.length >= 8) {
    await Promise.race(pending); pending = [];
  }
}
await Promise.all(pending);
