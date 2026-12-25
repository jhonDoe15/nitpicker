for (const part of toChunks(urls, urls.length)) {
  await Promise.all(part.map((item) => fetch(item)));
}
