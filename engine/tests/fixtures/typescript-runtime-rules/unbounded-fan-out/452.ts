let pending = [];
const most = urls.length;
for (const url of urls) {
  pending.push(fetch(url));
  if (others.length >= 8) {
    await Promise.all(pending); pending = [];
  }
}
await Promise.all(pending);
