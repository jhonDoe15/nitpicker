
export function read({ files }: { files: [File] | [File, File] }, rows: Row[]) { return files.map((file) => rows.filter((row) => row.id === file.id)); }
