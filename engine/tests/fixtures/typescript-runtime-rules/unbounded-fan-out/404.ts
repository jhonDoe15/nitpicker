const parts = makeBatches(urls, size);
while (parts.length > 0) {
  await Promise.all(parts.shift().map((item) => fetch(item)));
}
