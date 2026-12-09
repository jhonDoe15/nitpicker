export function parse(text: string) {
  try {
    return new URL(text);
  } finally {
    console.info("done");
  }
}