import type { Kind } from './missing';
export function read(kind: Kind, rows: Row[]) { return kind.params.map((file) => rows.filter((row) => row.id === file.id)); }
