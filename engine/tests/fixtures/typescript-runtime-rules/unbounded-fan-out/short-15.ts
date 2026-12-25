let pending = [];
for (const url of urls) {
count += 1;
pending.push(fetch(url));
if (count % 8 === 0) { await Promise.all(pending); pending = []; }
}
await Promise.all(pending);
