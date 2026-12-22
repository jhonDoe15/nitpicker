const files = new Map<string, string>();

export function open(path: string) {
  const text = files.get(path);
  if (text === undefined) {
    throw new Error(path);
  }
  return text.trim();
}
export function read(path: string) {
  return open(path);
}
export function write(path: string, text: string) {
  files.set(path, text);
  return text.length;
}
export function list(folder: string) {
  return [...files.keys()].filter((path) => path.startsWith(folder));
}
export function drop(path: string) {
  return files.delete(path);
}
export class Unused {
  run(a: string, b: string, c: string) {
    return open(a + b + c);
  }
}
