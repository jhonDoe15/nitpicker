import { transpiled as untypedTranspiled } from '../../../../../scripts/typescript/emit.mjs';

export function called(untyped: unknown, values: readonly unknown[]): unknown {
  if (typeof untyped !== 'function') {
    throw new TypeError('The called module member is not a function');
  }
  const result: unknown = Reflect.apply(untyped, undefined, values);
  return result;
}

export const transpiled: (text: string, fileName: string, typescript: unknown) => string =
  untypedTranspiled;
