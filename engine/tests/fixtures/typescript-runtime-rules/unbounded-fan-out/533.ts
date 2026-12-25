function toBatches(rows: string[], options: Options) {}
export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, { size: 20 })) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
