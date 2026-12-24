for (let page = first; ; page = await client.get(page.next)) { if (!page.next) break; }
export {};
