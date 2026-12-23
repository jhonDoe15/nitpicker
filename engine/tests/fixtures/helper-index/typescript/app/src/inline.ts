import { sep } from 'node:path';
export function report(files: string[], root: string) {
  const shown = root.split(sep).join('/');
  const other = root.split(sep).join('.');
  return [shown, other, files];
}
