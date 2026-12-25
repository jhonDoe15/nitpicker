
export function read(files: Map<string, File>, rows: Row[]) { return files.map((file) => rows.filter((row) => row.id === file.id)); }
