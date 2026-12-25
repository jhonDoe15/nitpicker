const parts = toChunks(urls, 20);
parts.forEach(async (part) => { await Promise.all(part.map((item) => fetch(item))); });
