import { read, write, list, drop } from './io';

export function load(path: string) {
  return read(path);
}
export function store(path: string, text: string) {
  return write(path, text);
}
export function all(folder: string) {
  return list(folder);
}
export function forget(path: string) {
  return drop(path);
}
