const page = await client.list({ limit });
await Promise.all(page.items.map((item) => fetch(item)));
