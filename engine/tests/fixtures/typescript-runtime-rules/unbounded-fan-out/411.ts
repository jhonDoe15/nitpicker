let pending = [];
const most = urls.length;
for (const url of urls) {
  pending.push(fetch(url));
  if (8 <= pending.length || done) {
    await Promise.all(pending); pending.length = 0;
  }
}
await Promise.all(pending);
