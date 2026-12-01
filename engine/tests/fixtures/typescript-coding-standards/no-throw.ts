export function parse(text: string): number {
  if (text === '') {
    throw new Error('empty');
  }
  return Number(text);
}

export const fail = (reason: string) => {
  throw new Error(reason)
};

export function quiet(value: number): number {
  return value + 1;
}
