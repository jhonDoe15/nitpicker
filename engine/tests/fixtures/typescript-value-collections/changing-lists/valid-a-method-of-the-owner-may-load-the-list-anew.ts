export function all(repo: Repo, ids: string[]) { for (const id of ids) { if (!new Set(repo.items).has(id)) { repo.load(id); } } }
