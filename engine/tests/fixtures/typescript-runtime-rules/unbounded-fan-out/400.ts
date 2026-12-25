for (const [index, part] of toChunks(urls, 20).entries()) {
  await Promise.all(part.map((item) => fetch(item)));
}
