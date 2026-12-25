import { ids, users } from './users';
for (const id of ids) { if (new Set(users).has(id)) { use(id); } }
