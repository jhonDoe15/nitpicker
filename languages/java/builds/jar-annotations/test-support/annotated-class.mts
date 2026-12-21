type Name = string | { readonly index: number } | { readonly raw: string };

type ValueSpec =
  | { readonly kind: 'string'; readonly text: Name }
  | { readonly kind: 'enum' }
  | { readonly kind: 'int' }
  | { readonly kind: 'annotation'; readonly annotation: AnnotationSpec }
  | { readonly kind: 'array'; readonly items: readonly ValueSpec[] };

type AnnotationSpec = {
  readonly type: Name;
  readonly strings?: Readonly<Record<string, string | readonly string[]>>;
  readonly elements?: readonly { readonly name: Name; readonly value: ValueSpec }[];
};

export type ClassSpec = {
  readonly name: string;
  readonly annotationType?: true;
  readonly onClass?: readonly AnnotationSpec[];
  readonly onField?: readonly AnnotationSpec[];
  readonly onMethodParameters?: readonly (readonly AnnotationSpec[])[];
  readonly skippedAttributes?: readonly Name[];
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

type Constants = ReturnType<typeof pool>;

function indexOf(
  constants: Constants,
  name: Name,
  wrap: (text: string) => string = String,
): number {
  if (typeof name === 'string') {
    return constants.utf(wrap(name));
  }
  return 'raw' in name ? constants.utf(name.raw) : name.index;
}

function valueBytes(constants: Constants, value: ValueSpec): Buffer {
  switch (value.kind) {
    case 'string':
      return Buffer.concat([Buffer.from('s'), u2(indexOf(constants, value.text))]);
    case 'enum':
      return Buffer.concat([Buffer.from('e'), u4(0)]);
    case 'int':
      return Buffer.concat([Buffer.from('I'), u2(0)]);
    case 'annotation':
      return Buffer.concat([Buffer.from('@'), annotationBytes(constants, value.annotation)]);
    case 'array':
      return Buffer.concat([
        Buffer.from('['),
        u2(value.items.length),
        ...value.items.map((item) => valueBytes(constants, item)),
      ]);
  }
}

function annotationBytes(constants: Constants, spec: AnnotationSpec): Buffer {
  const strings = Object.entries(spec.strings ?? {}).map(([element, value]) => ({
    name: element,
    value: {
      kind: 'array' as const,
      items: (typeof value === 'string' ? [value] : value).map((text) => ({
        kind: 'string' as const,
        text,
      })),
    },
  }));
  const pairs = [...strings, ...(spec.elements ?? [])].map(({ name, value }) =>
    Buffer.concat([u2(indexOf(constants, name)), valueBytes(constants, value)]),
  );
  return Buffer.concat([
    u2(indexOf(constants, spec.type, (text) => `L${text};`)),
    u2(pairs.length),
    ...pairs,
  ]);
}

function parameterAttribute(
  constants: Constants,
  parameters: readonly (readonly AnnotationSpec[])[],
): Buffer {
  const body = Buffer.concat([
    Buffer.from([parameters.length]),
    ...parameters.flatMap((specs) => [
      u2(specs.length),
      ...specs.map((spec) => annotationBytes(constants, spec)),
    ]),
  ]);
  return Buffer.concat([
    u2(constants.utf('RuntimeVisibleParameterAnnotations')),
    u4(body.length),
    body,
  ]);
}

const SKIPPED_BYTES = Buffer.from([1, 2, 3]);

function skippedAttribute(constants: Constants, name: Name): Buffer {
  return Buffer.concat([u2(indexOf(constants, name)), u4(SKIPPED_BYTES.length), SKIPPED_BYTES]);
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
  onMethodParameters = [],
  skippedAttributes = [],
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
  const method =
    onMethodParameters.length === 0
      ? []
      : [
          u2(ACC_PUBLIC),
          u2(constants.utf('method')),
          u2(constants.utf('()V')),
          u2(1),
          parameterAttribute(constants, onMethodParameters),
        ];
  const classAttributes = [
    ...(onClass.length === 0 ? [] : [attribute(constants, onClass)]),
    ...skippedAttributes.map((name) => skippedAttribute(constants, name)),
  ];
  const flags = annotationType === true ? ACC_PUBLIC | ACC_INTERFACE | ACC_ANNOTATION : ACC_PUBLIC;
  const body = Buffer.concat([
    u2(flags),
    u2(thisClass),
    u2(0),
    u2(0),
    u2(field.length === 0 ? 0 : 1),
    ...field,
    u2(method.length === 0 ? 0 : 1),
    ...method,
    u2(classAttributes.length),
    ...classAttributes,
  ]);
  return Buffer.concat([HEADER, constants.bytes(), body]);
}
