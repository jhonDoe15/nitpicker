import {
  CLASS_HEADER_BYTES,
  classReader,
  readConstantPool,
  type ClassReader,
  type ConstantPool,
} from '../classes/class-file.mts';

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

function descriptorName(descriptor: string): string {
  return descriptor.startsWith('L') && descriptor.endsWith(';')
    ? descriptor.slice(1, -1)
    : descriptor;
}

function stringsOf(reader: ClassReader, pool: ConstantPool): string[] {
  const tag = reader.u1();
  if (tag === STRING_TAG) {
    return [pool.utf.get(reader.u2()) ?? ''];
  }
  if (tag === ARRAY_TAG) {
    const found: string[] = [];
    for (let remaining = reader.u2(); remaining > 0; remaining -= 1) {
      found.push(...stringsOf(reader, pool));
    }
    return found;
  }
  if (tag === ANNOTATION_TAG) {
    readAnnotation(reader, pool);
  } else if (tag === ENUM_TAG) {
    reader.skip(4);
  } else {
    reader.skip(2);
  }
  return [];
}

function readAnnotation(reader: ClassReader, pool: ConstantPool): ReadAnnotation {
  const type = descriptorName(pool.utf.get(reader.u2()) ?? '');
  const strings: Record<string, string[]> = Object.create(null) as Record<string, string[]>;
  for (let remaining = reader.u2(); remaining > 0; remaining -= 1) {
    const element = pool.utf.get(reader.u2()) ?? '';
    const found = stringsOf(reader, pool);
    if (found.length > 0) {
      (strings[element] ??= []).push(...found);
    }
  }
  return { type, strings };
}

function readAnnotations(reader: ClassReader, pool: ConstantPool): ReadAnnotation[] {
  const found: ReadAnnotation[] = [];
  for (let remaining = reader.u2(); remaining > 0; remaining -= 1) {
    found.push(readAnnotation(reader, pool));
  }
  return found;
}

function readParameterAnnotations(reader: ClassReader, pool: ConstantPool): ReadAnnotation[] {
  const found: ReadAnnotation[] = [];
  for (let parameters = reader.u1(); parameters > 0; parameters -= 1) {
    found.push(...readAnnotations(reader, pool));
  }
  return found;
}

function readAttributes(reader: ClassReader, pool: ConstantPool): ReadAnnotation[] {
  const found: ReadAnnotation[] = [];
  for (let remaining = reader.u2(); remaining > 0; remaining -= 1) {
    const name = pool.utf.get(reader.u2()) ?? '';
    const length = reader.u4();
    if (name === VISIBLE) {
      found.push(...readAnnotations(reader, pool));
    } else if (name === VISIBLE_PARAMETERS) {
      found.push(...readParameterAnnotations(reader, pool));
    } else {
      reader.skip(length);
    }
  }
  return found;
}

function readMembers(reader: ClassReader, pool: ConstantPool): ReadAnnotation[] {
  const found: ReadAnnotation[] = [];
  for (let remaining = reader.u2(); remaining > 0; remaining -= 1) {
    reader.skip(6);
    found.push(...readAttributes(reader, pool));
  }
  return found;
}

export function classAnnotations(bytes: Buffer): ClassAnnotations {
  const reader = classReader(bytes);
  reader.skip(CLASS_HEADER_BYTES);
  const pool = readConstantPool(reader);
  const flags = reader.u2();
  const name = pool.className(reader.u2());
  reader.skip(2);
  reader.skip(reader.u2() * 2);
  const onMembers = [...readMembers(reader, pool), ...readMembers(reader, pool)];
  return {
    name,
    isAnnotation: (flags & ANNOTATION_FLAG) !== 0,
    onClass: readAttributes(reader, pool),
    onMembers,
  };
}
