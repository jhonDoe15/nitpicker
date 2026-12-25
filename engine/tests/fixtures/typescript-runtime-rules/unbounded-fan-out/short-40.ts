let pending = [];
for (const url of urls) {
pending.push(fetch(url));
if (done) continue;
await Promise.all(pending);
pending = [];
}
await Promise.all(pending);
