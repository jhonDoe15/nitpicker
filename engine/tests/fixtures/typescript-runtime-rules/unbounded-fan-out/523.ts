export async function run(rows, input, size: Campaign) {
  for (const part of toBatches(rows, size)) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
