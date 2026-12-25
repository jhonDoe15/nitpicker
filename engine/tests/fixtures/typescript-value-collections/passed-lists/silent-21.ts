
export function read(files: ReadonlyArray<[File, File]>, rows: Row[]) { return files[0].map((file) => rows.filter((row) => row.id === file.id)); }
