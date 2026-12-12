// Writes regexpp's tree of each `[source, flags]` line of a cases file in the compact form of the engine's
// `regexp::ast::tests::shape`, and with `collect` gathers cases: every regular expression literal in the given files.
// Usage: node engine/parity/regexp-ast-expected.mts trees <cases> <out>
//        node engine/parity/regexp-ast-expected.mts collect <file list> <cases>
import { readFileSync, writeFileSync } from 'node:fs';
import { RegExpParser, type AST } from '@eslint-community/regexpp';
import { parseSync } from 'oxc-parser';

type Shaped = AST.Node & { readonly type: string };

function extra(node: Shaped): string {
  switch (node.type) {
    case 'Character':
      return String(node.value);
    case 'Quantifier':
      return `${node.min},${node.max === Infinity ? 'inf' : node.max},${node.greedy}`;
    case 'Assertion': {
      const kind = node.kind.charAt(0).toUpperCase() + node.kind.slice(1);
      return `${kind},${'negate' in node ? node.negate : false}`;
    }
    case 'CharacterSet': {
      const kind = node.kind === 'any' ? 'Any' : node.kind.charAt(0).toUpperCase() + node.kind.slice(1);
      const strings = node.kind === 'property' && node.strings;
      return `${kind},${'negate' in node ? node.negate : false},${strings}`;
    }
    case 'CharacterClass':
      return `${node.negate},${node.unicodeSets}`;
    case 'ExpressionCharacterClass':
      return String(node.negate);
    case 'CapturingGroup':
      return node.name ?? '';
    case 'Backreference':
      return [node.resolved]
        .flat()
        .map((group) => group.start)
        .join('/');
    default:
      return '';
  }
}

function children(node: Shaped): readonly Shaped[] {
  switch (node.type) {
    case 'Pattern':
    case 'Group':
    case 'CapturingGroup':
    case 'ClassStringDisjunction':
      return node.alternatives;
    case 'Assertion':
      return 'alternatives' in node ? node.alternatives : [];
    case 'Alternative':
    case 'CharacterClass':
    case 'StringAlternative':
      return node.elements;
    case 'Quantifier':
      return [node.element];
    case 'CharacterClassRange':
      return [node.min, node.max];
    case 'ExpressionCharacterClass':
      return [node.expression];
    case 'ClassIntersection':
    case 'ClassSubtraction':
      return [node.left, node.right];
    default:
      return [];
  }
}

function shape(node: Shaped): string {
  const inner = children(node).map(shape).join(' ');
  return `${node.type}[${node.start},${node.end}]{${extra(node)}}(${inner})`;
}

const parser = new RegExpParser();

function tree(source: string, flags: string): string {
  try {
    const unicode = flags.includes('u');
    const unicodeSets = flags.includes('v');
    return shape(parser.parsePattern(source, 0, source.length, { unicode, unicodeSets }) as Shaped);
  } catch {
    return 'invalid';
  }
}

function literals(file: string): string[] {
  const text = readFileSync(file, 'utf8');
  const found: string[] = [];
  const visit = (value: unknown): void => {
    if (Array.isArray(value)) {
      value.forEach(visit);
    } else if (typeof value === 'object' && value !== null) {
      const regex: unknown = Reflect.get(value, 'regex');
      const pattern: unknown = typeof regex === 'object' && regex !== null ? Reflect.get(regex, 'pattern') : null;
      if (typeof pattern === 'string' && !/\p{Cs}/u.test(pattern)) {
        found.push(JSON.stringify([pattern, Reflect.get(Object(regex), 'flags')]));
      }
      Object.values(value).forEach(visit);
    }
  };
  visit(parseSync(file, text).program);
  return found;
}

const [mode, input = '', output = ''] = process.argv.slice(2);
const lines = readFileSync(input, 'utf8').split('\n').filter((line) => line !== '');
if (mode === 'collect') {
  writeFileSync(output, [...new Set(lines.flatMap(literals))].map((line) => `${line}\n`).join(''));
} else {
  const cases = lines.map((line) => JSON.parse(line) as [string, string]);
  writeFileSync(output, cases.map(([source, flags]) => `${tree(source, flags)}\n`).join(''));
}
