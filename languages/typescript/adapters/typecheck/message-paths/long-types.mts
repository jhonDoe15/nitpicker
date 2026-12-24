const SHORTENED_FROM = 160;
const CUT_FROM = 300;
const LONGEST_CHECKOUT = 60;
const TYPE_TEXT = /[^'\n]+/gu;
const ABSOLUTE_IMPORT = /import\("(?:\/|[a-z]:)/giu;
const WHOLE_REFERENCE = /^import\("[^"]*"\)(?:\.[\p{L}\p{N}_$]+)*/u;
const IMPORT_START = 'import("';
const LEFT_OUT = /\.\.\.(?![\p{L}\p{N}_$"[({])/u;

type Relocated = (text: string) => string;

function isShortenedSomewhere(type: string, imports: number, relocated: Relocated): boolean {
  return (
    LEFT_OUT.test(type) || relocated(type).length + imports * LONGEST_CHECKOUT >= SHORTENED_FROM
  );
}

function throughFirstReference(type: string, start: number, relocated: Relocated): string {
  const before = type.slice(0, start);
  const reference = WHOLE_REFERENCE.exec(type.slice(start))?.[0];
  const kept = `${before}${reference ?? ''}`;
  return reference !== undefined && relocated(kept).length + LONGEST_CHECKOUT < CUT_FROM
    ? kept
    : `${before}${IMPORT_START}`;
}

export function withoutLongTypes(message: string, relocated: Relocated): string {
  return message.replaceAll(TYPE_TEXT, (type) => {
    const [first, ...others] = type.matchAll(ABSOLUTE_IMPORT);
    return first !== undefined && isShortenedSomewhere(type, others.length + 1, relocated)
      ? throughFirstReference(type, first.index, relocated)
      : type;
  });
}
