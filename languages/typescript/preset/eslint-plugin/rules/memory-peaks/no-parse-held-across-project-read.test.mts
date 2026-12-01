import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-parse-held-across-project-read.mts';

const tester = typescriptRuleTester();

function invalid(code: string) {
  return { code, errors: [{ messageId: 'heldParse' }] };
}

tester.run('no-parse-held-across-project-read', rule, {
  valid: [
    // the parse lives in its own function, so it is dropped before the second read
    "function parsedFacts(files) { const parsed = files.map((file) => ({ file, tree: parse(readFileSync(file, 'utf8')) })); return { definitions: parsed.flatMap(definitionsOf) }; } export function projectFacts(root, files) { return { ...parsedFacts(files), units: readUnitTrees(root, files) }; }",
    // the second read needs the parse results
    'export function f(files) { const parsed = files.map((file) => parse(file)); return readAll(files, parsed); }',
    // the array is used after the second read
    'export function f(files) { const parsed = files.map((file) => parse(file)); const units = readUnitTrees(files); return { units, count: parsed.length }; }',
    // the second read is of another list
    'export function f(files, others) { const parsed = files.map((file) => parse(file)); const facts = parsed.map(factOf); return { facts, units: readUnitTrees(others) }; }',
    // the map does no parse or read
    'export function f(files) { const names = files.map((file) => file.trim()); return readUnitTrees(files); }',
    // a literal list of a handful of items
    "export function f() { const parsed = ['a', 'b'].map((file) => parse(file)); return readUnitTrees(files); }",
    "export function f(files) { const parsed = files['map']((file) => parse(file)); return readUnitTrees(files); }",
    'export function f(files) { const parsed = files.map((file) => handlers[file.kind](file)); return readUnitTrees(files); }',
  ],
  invalid: [
    invalid(
      "export function projectFacts(root, files) { const parsed = files.map((file) => ({ file, tree: parse(readFileSync(file, 'utf8')) })); const definitions = parsed.flatMap(definitionsOf); return { definitions, units: readUnitTrees(root, files) }; }",
    ),
    invalid(
      "export function f(files) { const parsed = files.map((file) => JSON.parse(readFileSync(file, 'utf8'))); const names = parsed.map((entry) => entry.name); const second = JSON.parse(execFileSync(tool, files)); return { names, second }; }",
    ),
    invalid(
      'const g = (files) => { const trees = files.flatMap((file) => parseFile(file)); const total = trees.length; const units = parseAll(files); return { total, units }; };',
    ),
  ],
});
