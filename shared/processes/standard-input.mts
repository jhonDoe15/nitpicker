export async function readStandardInput(
  input: AsyncIterable<unknown> = process.stdin,
): Promise<Buffer> {
  const chunks: Buffer[] = [];
  for await (const chunk of input) {
    const bytes: unknown = chunk;
    if (Buffer.isBuffer(bytes)) {
      chunks.push(bytes);
    }
  }
  return Buffer.concat(chunks);
}
