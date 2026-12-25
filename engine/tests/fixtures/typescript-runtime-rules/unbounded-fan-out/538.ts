function toBatches(rows: string[], open?: boolean) {}
export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, input.open)) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
