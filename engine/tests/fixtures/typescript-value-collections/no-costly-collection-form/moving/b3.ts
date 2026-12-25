export function useX(ids: string[]) { const rowsRef = useRef<Row[]>([]); return ids.map((id) => rowsRef.current.find((r) => r.id === id)); }
