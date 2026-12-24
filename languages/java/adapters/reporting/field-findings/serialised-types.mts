import { classAt, methodAt, parenthesisEnd, type JavaSource } from '../source-facts/java-model.mts';
import type { SourceIndex } from '../source-facts/source-index.mts';

const WRITE_CALL =
  /\b(?:toJson|writeValueAsString|writeValueAsBytes|writeValue|valueToTree)\s*\(/gu;
const CREATED = /\bnew\s+(?:[a-z]\w*\s*\.\s*)*([A-Z][\w$]*)/gu;
const FACTORY = /(?<![.\w$])([A-Z][\w$]*)\s*\.\s*[a-z_][\w$]*\s*\(/gu;
const VARIABLE = /(?<![\w$])(?<!(?<!\bthis)\.)(?!this\b)[a-z_][\w$]*(?![\w$]*\s*[(.])/gu;
const THIS = /(?<![.\w$])this(?![\w$]*\s*\.)\b/u;
const CAPITALIZED = /\b[A-Z][\w$]*/gu;
const REST_CONTROLLER = /@\s*(?:[\w$]+\s*\.\s*)*(?:RestController|ResponseBody)\b/u;
const RESPONSE_BODY = /@\s*(?:[\w$]+\s*\.\s*)*ResponseBody\b/u;
const MAPPING = /@\s*(?:[\w$]+\s*\.\s*)*(?:Get|Post|Put|Delete|Patch|Request)Mapping\b/u;

function typesIn(text: string, variable: string): string[] {
  const typed = String.raw`\b([A-Z][\w$]*(?:\s*<[^;(){}=]*>)?(?:\s*\[\s*\])?)\s+${variable}\b`;
  const inferred = String.raw`\bvar\s+${variable}\s*=\s*new\s+([\w$.]+(?:\s*<[^;()]*>)?)`;
  return [typed, inferred].flatMap((pattern) =>
    [...text.matchAll(new RegExp(pattern, 'gu'))].flatMap(
      (match) => match[1]?.match(CAPITALIZED) ?? [],
    ),
  );
}

/** The types a variable is declared with in the method around an offset, or else as a field. */
function declaredTypes(source: JavaSource, offset: number, variable: string): string[] {
  const method = methodAt(source, offset);
  const local =
    method === undefined ? [] : typesIn(source.clean.slice(method.start, method.end), variable);
  const fields = classAt(source, offset)?.members.filter((member) => member.kind === 'field') ?? [];
  return local.length > 0 ? local : fields.flatMap((field) => typesIn(field.header, variable));
}

/** The types named by the return type of each request handler whose value Spring writes into the response. */
function returnedTypes(source: JavaSource): string[] {
  return source.classes.flatMap((found) => {
    const before = source.clean.slice(0, found.start);
    const from = Math.max(...[';', '{', '}'].map((end) => before.lastIndexOf(end)));
    const writesBodies = REST_CONTROLLER.test(before.slice(from + 1));
    return found.members.flatMap((member) => {
      if (member.kind !== 'method') {
        return [];
      }
      const written = source.clean.slice(member.start, member.bodyStart);
      const handled = MAPPING.test(written) && (writesBodies || RESPONSE_BODY.test(written));
      const returned = member.header.slice(0, member.header.indexOf(`${member.name}(`));
      return handled ? (returned.match(CAPITALIZED) ?? []) : [];
    });
  });
}

/** Simple names of the classes whose objects a JSON library is asked to write out. */
export function serialisedTypes(index: SourceIndex): string[] {
  return index.files().flatMap((file) => {
    const source = index.source(file);
    if (source === undefined) {
      return [];
    }
    const written = [...source.clean.matchAll(WRITE_CALL)].flatMap((match) => {
      const open = match.index + match[0].length - 1;
      const given = source.clean.slice(open + 1, parenthesisEnd(source.clean, open));
      const created = [...given.matchAll(CREATED), ...given.matchAll(FACTORY)];
      const held = (given.match(VARIABLE) ?? []).flatMap((name) =>
        declaredTypes(source, open, name),
      );
      const self = THIS.test(given) ? [classAt(source, open)?.name ?? ''] : [];
      return [...created.map((found) => found[1] ?? ''), ...held, ...self];
    });
    return [...written, ...returnedTypes(source)];
  });
}
