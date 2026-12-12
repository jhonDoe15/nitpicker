export function pick(count: number, label: string | undefined): string {
  if (count) {
    return label || 'none';
  }
  return '';
}
