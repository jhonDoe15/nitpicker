const MAX_ARGUMENT_BYTES = 512 * 1024;

export function argumentSlices(
  files: readonly string[],
  maxBytes: number = MAX_ARGUMENT_BYTES,
): string[][] {
  const slices: string[][] = [];
  let bytes = Infinity;
  for (const file of files) {
    const size = Buffer.byteLength(file) + 1;
    if (bytes + size > maxBytes) {
      slices.push([]);
      bytes = 0;
    }
    slices.at(-1)?.push(file);
    bytes += size;
  }
  return slices;
}
