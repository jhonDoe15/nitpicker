for (const part of toChunks(urls, Math.ceil(urls.length / 8))) {
  await Promise.all(part.map((item) => fetch(item)));
}
