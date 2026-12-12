export function size(count: number): string {
  if (count > 10) {
    return 'many';
  }
  if (count > 20) {
    return 'lots';
  }
  return 'few';
}
export function label(kind: string): string {
  if (kind === 'none') {
    return '';
  }
  return kind === 'none' ? '-' : kind;
}
