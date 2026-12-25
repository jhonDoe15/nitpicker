const batches = toBatches(urls, this.batchSize);
for await (const batch of batches) {
  const requests = batch.map((item) => fetch(item));
  await Promise.all(requests);
}
