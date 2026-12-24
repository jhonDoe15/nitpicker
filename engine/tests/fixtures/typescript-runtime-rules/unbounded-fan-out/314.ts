const pending = [];
for (const url of urls) {
  pending.push(fetch(url));
  if (pending.length === 8) {
    console.log("many requests");
  }
}
await Promise.all(pending);
