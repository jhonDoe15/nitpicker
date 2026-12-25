
export function read(files: [File, File] = none, rows: Row[]) { return files.map((file) => rows.filter((row) => row.id === file.id)); }
