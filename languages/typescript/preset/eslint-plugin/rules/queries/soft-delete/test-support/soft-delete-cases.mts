type Case = {
  readonly code: string;
  readonly options: [{ readonly orms: readonly string[]; readonly filters: readonly unknown[] }];
};
type Invalid = Case & { readonly errors: { readonly messageId: 'unfiltered' }[] };
type Cases = {
  readonly valid: (code: string, filters?: readonly unknown[]) => Case;
  readonly invalid: (code: string, filters?: readonly unknown[]) => Invalid;
};

export function softDeleteCases(orms: readonly string[], defaults: readonly unknown[]): Cases {
  function valid(code: string, filters: readonly unknown[] = defaults): Case {
    return { code, options: [{ orms, filters }] };
  }
  function invalid(code: string, filters: readonly unknown[] = defaults): Invalid {
    return { ...valid(code, filters), errors: [{ messageId: 'unfiltered' }] };
  }
  return { valid, invalid };
}
