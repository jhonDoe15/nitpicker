let pending = [];
for (let i = 0; i < urls.length; i++) {
pending.push(fetch(urls[i]));
if ((i - 1) % 8 === 0) { await Promise.all(pending); pending = []; }
}
await Promise.all(pending);
