const UTF8_HEADER_BYTES = 3;
const CLASS_MAGIC = [0xca, 0xfe, 0xba, 0xbe];
const JAVA_21_MAJOR = 65;
const PUBLIC_SUPER_ACCESS = 0x21;
const CONSTANT_CLASS = 7;
const CONSTANT_LONG = 5;
const LONG_BYTES = 8;
const SOURCE_FILE_NAME_INDEX = 5;
const SOURCE_FILE_VALUE_INDEX = 6;
const FIELD_NAME_INDEX = 7;
const FIELD_DESCRIPTOR_INDEX = 8;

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
  members = 'one-field',
}: {
  readonly sourceFile?: string;
  readonly members?: 'one-field' | 'none';
}): Buffer {
  const withMember = members === 'one-field';
  const constants = [
    utf8('demo/Sample'),
    Buffer.concat([Buffer.from([CONSTANT_CLASS]), u16(1)]),
    Buffer.concat([Buffer.from([CONSTANT_LONG]), Buffer.alloc(LONG_BYTES)]),
    utf8('SourceFile'),
    utf8(sourceFile ?? 'unused'),
    utf8('field'),
    utf8('I'),
  ];
  const slots = 1 + 1 + 1 + 2 + 1 + 1 + 1;
  const field = u16(0, FIELD_NAME_INDEX, FIELD_DESCRIPTOR_INDEX, 0);
  return Buffer.concat([
    Buffer.from(CLASS_MAGIC),
    u16(0, JAVA_21_MAJOR, slots + 1),
    ...constants,
    u16(PUBLIC_SUPER_ACCESS, 2, 0, 0),
    withMember ? u16(1) : u16(0),
    ...(withMember ? [field] : []),
    u16(0),
    sourceFile === undefined
      ? u16(0)
      : Buffer.concat([
          u16(1),
          u16(SOURCE_FILE_NAME_INDEX),
          Buffer.from([0, 0, 0, 2]),
          u16(SOURCE_FILE_VALUE_INDEX),
        ]),
  ]);
}
