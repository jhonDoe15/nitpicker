for (const part of mergeBatches(urls, others)) {
  await Promise.all(part.map((item) => fetch(item)));
}
