for (const batch of toBatches(urls)) {
  await Promise.all(batch.map((item) => fetch(item)));
}
