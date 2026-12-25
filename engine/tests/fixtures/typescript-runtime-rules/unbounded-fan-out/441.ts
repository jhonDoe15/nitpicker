for (const part of this.toChunks(urls)) {
  await Promise.all(part.map((item) => fetch(item)));
}
