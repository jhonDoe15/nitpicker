class Users { users: User[] = []; has(ids: string[]) { return ids.map((id) => new Set(this.users).has(id)); } }
