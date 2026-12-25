export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, input.batchSize)) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
