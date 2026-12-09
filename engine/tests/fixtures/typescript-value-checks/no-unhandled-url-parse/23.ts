export function parse(text: string) {
  try {
    return new URL(text);
  } catch (error) {
    return { kind: "invalid-url", error };
  }
}