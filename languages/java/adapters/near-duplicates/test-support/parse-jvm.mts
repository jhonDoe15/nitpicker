import { Parser, type Node } from 'web-tree-sitter';
import type { Unit } from '../jvm-types.mts';
import { present } from '../tree/nodes.mts';
import { loadGrammar } from '../../../../../core/tooling/tree-sitter/grammar/load-grammar.mts';
import { kotlinUnits } from '../kotlin/units.mts';
import { javaUnits } from '../tree/units.mts';
import { shownShape } from './shape-views.mts';

export type JvmParser = (text: string, file: string) => Unit[];

async function jvmParser(
  grammar: 'java' | 'kotlin',
  unitsOf: (program: Node, file: string) => Unit[],
): Promise<JvmParser> {
  await Parser.init();
  const parser = new Parser();
  parser.setLanguage(await loadGrammar(grammar));
  return (text, file) => {
    const tree = present(parser.parse(text));
    try {
      return unitsOf(tree.rootNode, file);
    } finally {
      tree.delete();
    }
  };
}

export function javaParser(): Promise<JvmParser> {
  return jvmParser('java', javaUnits);
}

export function kotlinParser(): Promise<JvmParser> {
  return jvmParser('kotlin', kotlinUnits);
}

export type JvmGrammar = {
  readonly parser: Parser;
  readonly unitsOf: (program: Node, file: string) => Unit[];
};

export async function jvmGrammars(): Promise<{ java: JvmGrammar; kotlin: JvmGrammar }> {
  await Parser.init();
  const [java, kotlin] = await Promise.all([loadGrammar('java'), loadGrammar('kotlin')]);
  function parserOf(language: typeof java): Parser {
    const parser = new Parser();
    parser.setLanguage(language);
    return parser;
  }
  return {
    java: { parser: parserOf(java), unitsOf: javaUnits },
    kotlin: { parser: parserOf(kotlin), unitsOf: kotlinUnits },
  };
}

type ShapeViews = {
  readonly unitsOf: (text: string) => string[];
  readonly bodyOf: (statement: string) => string;
};

function shapeViews(
  parse: JvmParser,
  file: string,
  wrapped: (statement: string) => string,
): ShapeViews {
  return {
    unitsOf: (text) => parse(text, file).map(({ name, tree }) => `${name} ${shownShape(tree)}`),
    bodyOf: (statement) => {
      const [unit] = parse(wrapped(statement), file);
      return shownShape(present(present(unit).tree.children[2]));
    },
  };
}

export async function javaShapes(): Promise<ShapeViews> {
  return shapeViews(
    await javaParser(),
    'A.java',
    (statement) => `class A { void f() { ${statement} } }`,
  );
}

export async function kotlinShapes(): Promise<ShapeViews> {
  return shapeViews(await kotlinParser(), 'A.kt', (statement) => `fun f() { ${statement} }`);
}
