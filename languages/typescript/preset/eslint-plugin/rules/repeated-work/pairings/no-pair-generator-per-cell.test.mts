import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-pair-generator-per-cell.mts';

const tester = typescriptRuleTester();

const PAIR = (pair: string) => ({ messageId: 'pairPerCell', data: { pair } });
const CELLS = `function* cells<R, C>(rows: Iterable<R>, columns: Iterable<C>): Generator<[R, C]> { for (const i of rows) { for (const j of columns) { yield [i, j]; } } }\n`;

tester.run('no-pair-generator-per-cell', rule, {
  valid: [
    `const columns = [...right.keys()];\nfor (const i of left.keys()) { for (const j of columns) { table[i * width + j] = 0; } }`,
    `function* values(rows: number[][]) { for (const row of rows) { for (const value of row) { yield value; } } }\nfor (const value of values(rows)) { totals[value] = 1; }`,
    `function* cells(rows: number[], columns: number[]) { for (const i of rows) { yield [i, columns.length]; } }\nfor (const [i, j] of cells(rows, columns)) { table[i * width + j] = 0; }`,
    `${CELLS}for (const [i, j] of cells(rows, columns)) { console.log(i, j); }`,
    `${CELLS}for (const [i, j] of cells(rows, columns)) { if (table[i * width + j] === 1) { break; } }`,
    `${CELLS}for (const pair of cells(rows, columns)) { table[pair[0]] = 0; }`,
    `declare function cells(rows: number[], columns: number[]): Iterable<[number, number]>;\nfor (const [i, j] of cells(rows, columns)) { table[i * width + j] = 0; }`,
    `for (const [i, j] of cells(rows, columns)) { table[i * width + j] = 0; }`,
    `let cells;\nfor (const [i, j] of cells(rows, columns)) { table[i * width + j] = 0; }`,
    `var cells = function* (rows: number[], columns: number[]) { for (const i of rows) { for (const j of columns) { yield [i, j]; } } };\nvar cells = 1;\nfor (const [i, j] of cells(rows, columns)) { table[i * width + j] = 0; }`,
    `${CELLS}let i: number, j: number;\nfor ([i, j] of cells(rows, columns)) { table[i * width + j] = 0; }`,
  ],
  invalid: [
    {
      code: `${CELLS}for (const [i, j] of cells([...left.keys()], [...right.keys()])) { table[i * width + j] = left[i] === right[j] ? 1 : 0; }`,
      errors: [PAIR('[a, b]')],
    },
    {
      code: `const cells = function* (rows: number[], columns: number[]) { for (let i = 0; i < rows.length; i++) { for (let j = 0; j < columns.length; j++) { yield [i, j]; } } };\nfor (const [i, j] of cells(rows, columns)) { counts[i][j] += 1; }`,
      errors: [PAIR('[a, b]')],
    },
    {
      code: `function* cells(rows: number[], columns: number[]) { for (const row of rows) { for (const column of columns) { yield { row, column }; } } }\nfor (const { row, column } of cells(rows, columns)) { table[row * width + column] = 0; }`,
      errors: [PAIR('{ a, b }')],
    },
  ],
});
