for (let page = first; page; page = await client.get(page.next)) { use(page); }
export {};
