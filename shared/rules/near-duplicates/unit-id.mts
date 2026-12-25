export function unitIdOf({ file, name }: { readonly file: string; readonly name: string }): string {
  return `${file}#${name}`;
}
