
export function read(files: null, rows: Row[]) { return files.map((file) => rows.filter((row) => row.id === file.id)); }
