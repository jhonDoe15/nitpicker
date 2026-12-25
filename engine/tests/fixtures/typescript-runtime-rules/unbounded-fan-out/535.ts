function toBatches(rows: string[], tags: string[]) {}
export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, input.tags)) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
