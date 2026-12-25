
export function read(files: keyof File, rows: Row[]) { return files.map((file) => rows.filter((row) => row.id === file.id)); }
