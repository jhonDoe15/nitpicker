export function name(text: string) {
  try {
    return 1;
  } catch {
    return decodeURIComponent(text);
  }
}