for (let page = first; page; page = await client.get(page.next)) { await repository.saveAll(page.items); }
export {};
