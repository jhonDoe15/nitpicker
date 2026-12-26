type Unreadable = { readonly kind: 'unreadable' };
export type JsonText = { readonly kind: 'json'; readonly value: unknown } | Unreadable;

export function parseJsonText(text: string): JsonText {
  try {
    const value: unknown = JSON.parse(text);
    return { kind: 'json', value };
  } catch {
    return { kind: 'unreadable' };
  }
}
