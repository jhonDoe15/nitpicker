
export function read(files: [File, ...File[]], rows: Row[]) { return files.map((file) => rows.filter((row) => row.id === file.id)); }
