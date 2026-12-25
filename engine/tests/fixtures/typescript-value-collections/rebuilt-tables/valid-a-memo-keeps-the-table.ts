export function List({ users, ids }: Props) { const known = useMemo(() => new Set(users), [users]); return ids.map((id) => known.has(id)); }
