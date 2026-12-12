export function parse(texts: string[]) {
  try {
    return texts.map((text) => new URL(text));
  } catch (error) {
    return { kind: "invalid-url", error };
  }
}