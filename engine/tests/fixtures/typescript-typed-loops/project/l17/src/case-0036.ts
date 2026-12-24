async function run(ids) { outer: for (const group of groups) { for (const id of group) { if (id.open) { const row = await repository.findById(id); continue outer; } } } }
export {};
