export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, size)) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
