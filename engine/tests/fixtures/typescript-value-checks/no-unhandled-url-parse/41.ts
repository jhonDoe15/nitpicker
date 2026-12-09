export function name(text: string) {
  try {
    return function later() { return decodeURIComponent(text); };
  } catch (error) {
    return error;
  }
}