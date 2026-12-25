for (let i = 0; i < n; i += 1) {
  await Promise.all(makeBatches(urls, size)[i].map((item) => fetch(item)));
}
