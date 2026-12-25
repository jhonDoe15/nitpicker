import type { Shape } from './pages';
export function read(shape: Readonly<Shape>, rows: Row[]) { return shape.files.map((file) => rows.filter((row) => row.id === file.id)); }
