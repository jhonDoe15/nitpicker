
export function read(files: { 'a-b': [File, File]; [key: string]: unknown }, rows: Row[]) { return Object.entries(files).map((file) => rows.filter((row) => row.id === file.id)); }
