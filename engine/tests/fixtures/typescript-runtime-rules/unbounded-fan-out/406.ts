const running = [];
for (let i = 0; i < Math.min(urls.length, 8); i += 1) {
  running.push(fetch(urls[i]));
}
await Promise.all(running);
