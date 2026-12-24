import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';

const JAVA_ONLY = /&&|\\[pPvc0]|\[(?:[^\\\]]|\\.)*\[/u;

export function javaPattern(text: string): RegExp | undefined {
  return JAVA_ONLY.test(text) ? undefined : valueOr(() => new RegExp(text, 'u'), undefined);
}
