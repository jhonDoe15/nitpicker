import { callUntyped } from '../../typed/java-values.mts';

export function isJoin(value: unknown): value is () => unknown {
  return typeof value === 'function';
}

export function joinedPart(options: Readonly<Record<string, unknown>>, name: string): unknown {
  const join = options[name];
  return isJoin(join) ? callUntyped(join) : undefined;
}
