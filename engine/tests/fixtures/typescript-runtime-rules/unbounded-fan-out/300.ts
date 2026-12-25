const parts = chunkArray(urls, 20);
for (const part of parts) {
  await Promise.all(part.map((item) => fetch(item)));
}
