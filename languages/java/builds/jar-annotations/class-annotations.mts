import {
  CLASS_HEADER_BYTES,
  classReader,
  readConstantPool,
  type ClassReader,
  type ConstantPool,
} from '../class-file/class-file.mts';

export type ReadAnnotation = {
  readonly type: string;
  readonly strings: Readonly<Record<string, readonly string[]>>;
};

export type ClassAnnotations = {
  readonly name: string;
  readonly isAnnotation: boolean;
  readonly onClass: readonly ReadAnnotation[];
  readonly onMembers: readonly ReadAnnotation[];
};

const ANNOTATION_FLAG = 0x20_00;
const VISIBLE = 'RuntimeVisibleAnnotations';
const VISIBLE_PARAMETERS = 'RuntimeVisibleParameterAnnotations';
const STRING_TAG = 's'.charCodeAt(0);
const ARRAY_TAG = '['.charCodeAt(0);
const ANNOTATION_TAG = '@'.charCodeAt(0);
const ENUM_TAG = 'e'.charCodeAt(0);
const ENUM_VALUE_BYTES = 4;
const CONSTANT_VALUE_BYTES = 2;
const MEMBER_HEADER_BYTES = 6;
const U2_BYTES = 2;

function descriptorName(descriptor: string): string {
  return descriptor.startsWith('L') && descriptor.endsWith(';')
    ? descriptor.slice(1, -1)
    : descriptor;
}

function utfAt(pool: ConstantPool, index: number): string {
  return pool.utf.get(index) ?? '';
}

function times<T>(count: number, read: () => T): T[] {
  return Array.from({ length: count }, read);
}

function skipValue(reader: ClassReader, pool: ConstantPool, tag: number): string[] {
  if (tag === ARRAY_TAG) {
    return times(reader.u2(), () => stringsOf(reader, pool)).flat();
  }
  if (tag === ANNOTATION_TAG) {
    readAnnotation(reader, pool);
  } else {
    reader.skip(tag === ENUM_TAG ? ENUM_VALUE_BYTES : CONSTANT_VALUE_BYTES);
  }
  return [];
}

function stringsOf(reader: ClassReader, pool: ConstantPool): string[] {
  const tag = reader.u1();
  return tag === STRING_TAG ? [utfAt(pool, reader.u2())] : skipValue(reader, pool, tag);
}

function readAnnotation(reader: ClassReader, pool: ConstantPool): ReadAnnotation {
  const type = descriptorName(utfAt(pool, reader.u2()));
  const pairs = times(reader.u2(), (): [string, string[]] => [
    utfAt(pool, reader.u2()),
    stringsOf(reader, pool),
  ]);
  const strings = new Map<string, string[]>();
  for (const [element, found] of pairs) {
    if (found.length > 0) {
      strings.set(element, (strings.get(element) ?? []).concat(found));
    }
  }
  return { type, strings: Object.fromEntries(strings) };
}

function readAnnotations(reader: ClassReader, pool: ConstantPool): ReadAnnotation[] {
  return times(reader.u2(), () => readAnnotation(reader, pool));
}

function readParameterAnnotations(reader: ClassReader, pool: ConstantPool): ReadAnnotation[] {
  return times(reader.u1(), () => readAnnotations(reader, pool)).flat();
}

function readAttribute(reader: ClassReader, pool: ConstantPool): ReadAnnotation[] {
  const name = utfAt(pool, reader.u2());
  const length = reader.u4();
  if (name === VISIBLE) {
    return readAnnotations(reader, pool);
  }
  if (name === VISIBLE_PARAMETERS) {
    return readParameterAnnotations(reader, pool);
  }
  reader.skip(length);
  return [];
}

function readAttributes(reader: ClassReader, pool: ConstantPool): ReadAnnotation[] {
  return times(reader.u2(), () => readAttribute(reader, pool)).flat();
}

function readMembers(reader: ClassReader, pool: ConstantPool): ReadAnnotation[] {
  return times(reader.u2(), () => {
    reader.skip(MEMBER_HEADER_BYTES);
    return readAttributes(reader, pool);
  }).flat();
}

export function classAnnotations(bytes: Buffer): ClassAnnotations {
  const reader = classReader(bytes);
  reader.skip(CLASS_HEADER_BYTES);
  const pool = readConstantPool(reader);
  const flags = reader.u2();
  const name = pool.className(reader.u2());
  reader.skip(U2_BYTES);
  reader.skip(reader.u2() * U2_BYTES);
  const onMembers = [...readMembers(reader, pool), ...readMembers(reader, pool)];
  return {
    name,
    isAnnotation: (flags & ANNOTATION_FLAG) !== 0,
    onClass: readAttributes(reader, pool),
    onMembers,
  };
}
