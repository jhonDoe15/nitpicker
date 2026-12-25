const parts = toChunks(urls, 20);
await Promise.all(parts.map((part) => Promise.all(part.map((item) => fetch(item)))));
