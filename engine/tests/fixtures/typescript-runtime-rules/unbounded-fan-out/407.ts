const count = Math.min(urls.length, 8);
const running = [];
for (let i = 0; i < count; i += 1) {
  running.push(fetch(urls[i]));
}
await Promise.all(running);
