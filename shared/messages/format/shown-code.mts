const CODE_LIMIT = 80;

export function shownCode(value: unknown): string {
  const text = String(value).replaceAll(/\s+/gu, ' ').trim();
  const points = Array.from(text);
  return points.length > CODE_LIMIT ? `${points.slice(0, CODE_LIMIT).join('')}…` : text;
}
