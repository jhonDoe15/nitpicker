function toBatches(rows: string[], most: 10 | 20) {}
export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, 20)) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
