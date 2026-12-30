import { describe, expect, it } from 'vitest';
import { engineProjects, hasEngine, MODEL } from '../test-support/engine-projects.mts';

const { bothFacts } = engineProjects();
const CART = "import { Cart } from './model.js';\n";

describe.runIf(hasEngine(process.env))('CommonJS modules', () => {
  it.each([
    ['a module it requires', { 'src/case.js': 'const c = require("./model.js");\nexport { c };' }],
    [
      'names exported one by one',
      {
        'src/case.js': 'exports.size = () => 1;',
        'src/reader.js': "const { size } = require('./case.js');\nexports.read = () => size();",
      },
    ],
    [
      'names listed in one object',
      {
        'src/case.js':
          'const one = () => 1;\nfunction two() {}\nclass K { run() {} }\nmodule.exports = { one, two, K };',
        'src/reader.js':
          "const { one, two, K } = require('./case.js');\nconst all = require('./case.js');\nfunction go() { return [one(), two(), new K().run(), all.one()].map(one); }\nmodule.exports = { go };",
      },
    ],
    [
      'names a TypeScript file imports',
      {
        'src/case.js': 'function one() { return 1; }\nmodule.exports = { one };',
        'src/reader.ts':
          "import { one } from './case.js';\nimport * as all from './case.js';\nexport const go = () => one() + all.one();",
      },
    ],
    [
      'an object that is not only a list of names',
      {
        'src/case.js': 'function one() { return 1; }\nmodule.exports = { one, two: one };',
        'src/reader.js': "const { one } = require('./case.js');\nexport const go = () => one();",
      },
    ],
    [
      'an exported class',
      {
        'src/case.js': 'class K { run() { return 1; } }\nmodule.exports = K;',
        'src/reader.js':
          "const K = require('./case.js');\n/** @param {K} k */\nexport const go = (k) => k.run() + new K().run();",
      },
    ],
    ['an exported function', { 'src/case.js': 'module.exports = (all) => all.length;' }],
    [
      'a documented type of another file',
      {
        'src/case.js': "const { read } = require('./between');\nexports.read = read;",
        'src/between.ts': `${CART}export const read = (cart: Cart) => cart;`,
      },
    ],
    [
      'a script whose names are global',
      { 'src/case.js': 'exports.size = 1;', 'src/all.js': '/** @type {number} */\nvar all = 1;' },
    ],
    [
      'a file nothing resolves',
      { 'src/case.js': "const gone = require('./gone');\nexports.gone = gone;" },
    ],
  ])('gives the Node facts on the engine for %s', (_, files) => {
    const { engine, node } = bothFacts({ 'src/model.js': MODEL, ...files });

    expect(engine).toEqual(node);
  });
});
