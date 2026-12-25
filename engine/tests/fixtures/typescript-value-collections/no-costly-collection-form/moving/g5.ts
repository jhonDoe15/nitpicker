export const f = (rows: Row[]) => Array.from({ length: 3 }).map((_, i) => rows.find((r) => r.rank === i));
