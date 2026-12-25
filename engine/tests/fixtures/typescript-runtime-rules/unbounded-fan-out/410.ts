let pending = [];
const most = urls.length;
for (const url of urls) {
  pending.push(fetch(url));
  if (pending.length % 8 === 0) {
    await Promise.all(pending.splice(0));
  }
}
await Promise.all(pending);
