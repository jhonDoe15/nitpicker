const UTF8_HEADER_BYTES = 3;

export function utf8(text: string): Buffer {
  const bytes = Buffer.from(text, 'utf8');
  const header = Buffer.alloc(UTF8_HEADER_BYTES);
  header[0] = 1;
  header.writeUInt16BE(bytes.length, 1);
  return Buffer.concat([header, bytes]);
}

export function u16(...values: number[]): Buffer {
  const buffer = Buffer.alloc(2 * values.length);
  for (const [index, value] of values.entries()) {
    buffer.writeUInt16BE(value, 2 * index);
  }
  return buffer;
}

export function classFile({
  sourceFile,
  withMember = true,
}: {
  readonly sourceFile?: string;
  readonly withMember?: boolean;
}): Buffer {
  const constants = [
    utf8('demo/Sample'),
    Buffer.concat([Buffer.from([7]), u16(1)]),
    Buffer.concat([Buffer.from([5]), Buffer.alloc(8)]),
    utf8('SourceFile'),
    utf8(sourceFile ?? 'unused'),
    utf8('field'),
    utf8('I'),
  ];
  const slots = 1 + 1 + 1 + 2 + 1 + 1 + 1;
  const field = u16(0, 7, 8, 0);
  return Buffer.concat([
    Buffer.from([0xca, 0xfe, 0xba, 0xbe]),
    u16(0, 65, slots + 1),
    ...constants,
    u16(0x21, 2, 0, 0),
    withMember ? u16(1) : u16(0),
    ...(withMember ? [field] : []),
    u16(0),
    sourceFile === undefined
      ? u16(0)
      : Buffer.concat([u16(1), u16(5), Buffer.from([0, 0, 0, 2]), u16(6)]),
  ]);
}
