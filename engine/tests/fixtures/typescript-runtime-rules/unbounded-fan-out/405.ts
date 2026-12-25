const running = [];
for (let i = 0; i < Math.min(LIMIT, urls.length); i += 1) {
  running.push(fetch(urls[i]));
}
await Promise.all(running);
