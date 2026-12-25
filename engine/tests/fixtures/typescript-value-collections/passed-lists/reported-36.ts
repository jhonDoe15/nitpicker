
export function read(files: undefined | null, rows: Row[]) { return files.map((file) => rows.filter((row) => row.id === file.id)); }
