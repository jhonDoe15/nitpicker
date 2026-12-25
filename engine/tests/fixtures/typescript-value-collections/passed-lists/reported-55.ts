import type { Request } from 'express';
export function read(request: Request, rows: Row[]) { return request.params.map((file) => rows.filter((row) => row.id === file.id)); }
