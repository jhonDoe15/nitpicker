export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, input.key, 20)) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
