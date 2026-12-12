export function parse(text: string) {
  try {
    return new URL("https://shop.example/");
  } catch (error) {
    return new URL(text);
  }
}