export function called(value: unknown, input: unknown): unknown {
  if (typeof value !== 'function') {
    return undefined;
  }
  const result: unknown = Reflect.apply(value, undefined, [input]);
  return result;
}
