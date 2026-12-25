export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, new Date())) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
