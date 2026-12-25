let pending = [];
for (let i = 0; i < urls.length; i++) {
pending.push(fetch(urls[i]));
if (i % 8 === 7) continue;
await Promise.all(pending);
pending = [];
}
await Promise.all(pending);
