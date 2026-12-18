export function listedUpTo(items: readonly string[], limit: number): string {
  const listed = items.slice(0, limit).join(', ');
  const rest = items.length - limit;
  return rest > 0 ? `${listed} and ${String(rest)} more` : listed;
}
