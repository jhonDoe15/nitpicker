export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, true)) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
