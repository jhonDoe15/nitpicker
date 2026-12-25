let pending = [];
for (const url of urls) {
pending.push(fetch(url));
if (urls.length % 8 === 7) { await Promise.all(pending); pending = []; }
}
await Promise.all(pending);
