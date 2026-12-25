const pending = [];
for (const part of toChunks(urls, 20)) {
  for (const url of part) pending.push(fetch(url));
}
await Promise.all(pending);
