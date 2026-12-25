let pending = [];
for (const url of urls) {
pending.push(fetch(url));
if (pending.length < 8) continue;
await Promise.all(pending);
}
await Promise.all(pending);
