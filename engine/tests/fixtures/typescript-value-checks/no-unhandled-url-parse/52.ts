export function parse(text: string) {
  try {
    return function later() { return new URL(text); };
  } catch (error) {
    return error;
  }
}