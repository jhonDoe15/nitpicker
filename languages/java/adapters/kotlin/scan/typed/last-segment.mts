export function lastSegment(text: string): string {
  return text.slice(text.lastIndexOf('.') + 1);
}
