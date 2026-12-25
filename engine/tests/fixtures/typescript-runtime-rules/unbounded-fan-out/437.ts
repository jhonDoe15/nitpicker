for (const part of chunkBy(urls, (url) => url.host)) {
  await Promise.all(part.map((item) => fetch(item)));
}
