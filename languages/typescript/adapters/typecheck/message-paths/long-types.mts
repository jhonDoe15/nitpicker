const SHORTENED_FROM = 160;
const LONGEST_CHECKOUT = 60;
const TYPE_TEXT = /[^'\n]+/gu;
const ABSOLUTE_IMPORT = /import\("(?:\/|[a-z]:)/giu;
const IMPORT_START = 'import("';
const LEFT_OUT = /\.\.\.(?![\p{L}\p{N}_$"[({])/u;

type Relocated = (text: string) => string;

function isShortenedSomewhere(type: string, imports: number, relocated: Relocated): boolean {
  return (
    LEFT_OUT.test(type) || relocated(type).length + imports * LONGEST_CHECKOUT >= SHORTENED_FROM
  );
}

export function withoutLongTypes(message: string, relocated: Relocated): string {
  return message.replaceAll(TYPE_TEXT, (type) => {
    const [first, ...others] = type.matchAll(ABSOLUTE_IMPORT);
    return first !== undefined && isShortenedSomewhere(type, others.length + 1, relocated)
      ? `${type.slice(0, first.index)}${IMPORT_START}`
      : type;
  });
}
