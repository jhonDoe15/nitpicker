const { rows } = await client.list({ limit: 50 });
await Promise.all(rows.map((item) => fetch(item)));
