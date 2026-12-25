const parts = splitIntoChunks(urls, 20);
for (let index = 0; index < parts.length; index += 1) {
  const part = parts[index];
  await Promise.all(part.map((item) => fetch(item)));
}
