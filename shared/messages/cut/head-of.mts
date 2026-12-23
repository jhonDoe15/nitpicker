const HIGH_SURROGATE = /[\uD800-\uDBFF]/;

export function headOf(text: string, length: number): string {
  const end = HIGH_SURROGATE.test(text.charAt(length - 1)) ? length - 1 : length;
  return text.slice(0, end);
}
