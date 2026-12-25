const UTF8_MARK = Buffer.from([0xef, 0xbb, 0xbf]);
const UTF16_MARKS = [
  { mark: Buffer.from([0xff, 0xfe]), encoding: 'utf-16le' },
  { mark: Buffer.from([0xfe, 0xff]), encoding: 'utf-16be' },
];

export const LONGEST_MARK = UTF8_MARK.length;

export function beginsWithMark(bytes: Buffer): boolean {
  return [UTF8_MARK, ...UTF16_MARKS.map(({ mark }) => mark)].some((mark) =>
    startsWith(bytes, mark),
  );
}

export function decodedText(bytes: Buffer): string {
  if (startsWith(bytes, UTF8_MARK)) {
    return bytes.subarray(UTF8_MARK.length).toString('utf8');
  }
  const utf16 = UTF16_MARKS.find(({ mark }) => startsWith(bytes, mark));
  return utf16 === undefined
    ? bytes.toString('utf8')
    : new TextDecoder(utf16.encoding).decode(bytes);
}

function startsWith(bytes: Buffer, mark: Buffer): boolean {
  return bytes.subarray(0, mark.length).equals(mark);
}
