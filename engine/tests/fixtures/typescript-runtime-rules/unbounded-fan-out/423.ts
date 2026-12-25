let pending = [];
const most = urls.length;
for (const url of urls) {
  pending.push(fetch(url));
  if (pending.length >= 8) {
    const next = () => wait(); await Promise.all(pending); pending = []; next();
  }
}
await Promise.all(pending);
