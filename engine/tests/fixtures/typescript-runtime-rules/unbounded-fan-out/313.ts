const parts = chunkArray(urls, 20);
await Promise.all(parts.map((item) => fetch(item)));
