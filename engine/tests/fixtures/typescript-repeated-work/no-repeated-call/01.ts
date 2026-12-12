export async function f(path: string) { return (await stat(path)).size > 0 && (await stat(path)).isFile(); }
declare function stat(path: string): Promise<{ size: number; isFile(): boolean }>;