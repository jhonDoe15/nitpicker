function toBatches(rows: string[], most: string | number) {}
export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, 20)) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
