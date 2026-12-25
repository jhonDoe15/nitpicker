for (const part of toChunks(urls)) {
  await Promise.all(part.map((item) => fetch(item)));
}
