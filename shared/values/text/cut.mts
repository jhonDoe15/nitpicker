export function shortened(text: string, limit: number, mark: string): string {
  const points = Array.from(text);
  return points.length > limit ? `${points.slice(0, limit).join('')}${mark}` : text;
}

export function splitAtFirst(text: string, separator: string): [string, string | undefined] {
  const at = text.indexOf(separator);
  return at < 0 ? [text, undefined] : [text.slice(0, at), text.slice(at + separator.length)];
}

export function excerpt(value: unknown, limit: number): string {
  const text = String(value).replaceAll(/\s+/gu, ' ').trim();
  return shortened(text, limit, '…');
}
