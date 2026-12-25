function toBatches(rows: string[], most = 20) {}
export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, input.most)) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
