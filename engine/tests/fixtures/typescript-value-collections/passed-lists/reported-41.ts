import type { Shape } from './pages';
export function read(shape: Shape, rows: Row[]) { return shape.other.map((file) => rows.filter((row) => row.id === file.id)); }
