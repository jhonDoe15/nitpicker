type Missing = { readonly messageId: string; readonly data: { readonly call: string } };

export function missing(call: string): Missing[] {
  return [{ messageId: 'noTimeout', data: { call } }];
}
