type Prefixed = { readonly code: string; readonly errors: { readonly messageId: 'prefix' }[] };

export function prefixed(codes: readonly string[]): Prefixed[] {
  return codes.map((code) => ({ code, errors: [{ messageId: 'prefix' }] }));
}
