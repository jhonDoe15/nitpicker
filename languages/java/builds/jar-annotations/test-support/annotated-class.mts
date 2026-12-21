type AnnotationSpec = {
  readonly type: string;
  readonly strings?: Readonly<Record<string, string | readonly string[]>>;
};

export type ClassSpec = {
  readonly name: string;
  readonly annotationType?: true;
  readonly onClass?: readonly AnnotationSpec[];
  readonly onField?: readonly AnnotationSpec[];
};

const ACC_ANNOTATION = 0x20_00;
const ACC_PUBLIC = 0x00_01;
const ACC_INTERFACE = 0x02_00;
const U2_BYTES = 2;
const U4_BYTES = 4;
const UTF8_TAG = 1;
const CLASS_TAG = 7;
const HEADER = Buffer.from('cafebabe00000041', 'hex');

function u2(value: number): Buffer {
  const bytes = Buffer.alloc(U2_BYTES);
  bytes.writeUInt16BE(value);
  return bytes;
}

function u4(value: number): Buffer {
  const bytes = Buffer.alloc(U4_BYTES);
  bytes.writeUInt32BE(value);
  return bytes;
}

function pool(): {
  utf(text: string): number;
  classOf(name: string): number;
  bytes(): Buffer;
} {
  const entries: Buffer[] = [];
  const indexes = new Map<string, number>();
  function add(key: string, entry: () => Buffer): number {
    const known = indexes.get(key);
    if (known !== undefined) {
      return known;
    }
    entries.push(entry());
    indexes.set(key, entries.length);
    return entries.length;
  }
  function utf(text: string): number {
    return add(`u:${text}`, () => {
      const data = Buffer.from(text, 'utf8');
      return Buffer.concat([Buffer.from([UTF8_TAG]), u2(data.length), data]);
    });
  }
  return {
    utf,
    classOf: (name) => {
      const nameIndex = utf(name);
      return add(`c:${name}`, () => Buffer.concat([Buffer.from([CLASS_TAG]), u2(nameIndex)]));
    },
    bytes: () => Buffer.concat([u2(entries.length + 1), ...entries]),
  };
}

function annotationBytes(constants: ReturnType<typeof pool>, spec: AnnotationSpec): Buffer {
  const pairs = Object.entries(spec.strings ?? {}).map(([element, value]) => {
    const values = typeof value === 'string' ? [value] : value;
    return Buffer.concat([
      u2(constants.utf(element)),
      Buffer.from('['),
      u2(values.length),
      ...values.flatMap((text) => [Buffer.from('s'), u2(constants.utf(text))]),
    ]);
  });
  return Buffer.concat([u2(constants.utf(`L${spec.type};`)), u2(pairs.length), ...pairs]);
}

function attribute(constants: ReturnType<typeof pool>, specs: readonly AnnotationSpec[]): Buffer {
  const body = Buffer.concat([
    u2(specs.length),
    ...specs.map((spec) => annotationBytes(constants, spec)),
  ]);
  return Buffer.concat([u2(constants.utf('RuntimeVisibleAnnotations')), u4(body.length), body]);
}

export function annotatedClass({
  name,
  annotationType,
  onClass = [],
  onField = [],
}: ClassSpec): Buffer {
  const constants = pool();
  const thisClass = constants.classOf(name);
  const field =
    onField.length === 0
      ? []
      : [
          u2(ACC_PUBLIC),
          u2(constants.utf('field')),
          u2(constants.utf('I')),
          u2(1),
          attribute(constants, onField),
        ];
  const classAttributes = onClass.length === 0 ? [u2(0)] : [u2(1), attribute(constants, onClass)];
  const flags = annotationType === true ? ACC_PUBLIC | ACC_INTERFACE | ACC_ANNOTATION : ACC_PUBLIC;
  const body = Buffer.concat([
    u2(flags),
    u2(thisClass),
    u2(0),
    u2(0),
    u2(field.length === 0 ? 0 : 1),
    ...field,
    u2(0),
    ...classAttributes,
  ]);
  return Buffer.concat([HEADER, constants.bytes(), body]);
}
