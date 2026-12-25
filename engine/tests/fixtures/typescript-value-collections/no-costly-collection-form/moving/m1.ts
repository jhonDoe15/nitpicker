export function M({ keys }: P) { const ITEMS = useMemo(() => [{ key: 'a', run: go }, { key: 'b', run: stop }], []); return keys.map((k) => ITEMS.find((i) => i.key === k)); }
