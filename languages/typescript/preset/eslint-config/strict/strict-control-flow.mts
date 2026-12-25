import type { Linter } from 'eslint';
import { projectRunnerVocabulary } from '../../test-runner/vocabulary/runner-vocabulary.mts';
import { SYNTAX_EXCEPTION_HINT } from '../rule-hints.mts';

const loopMessage = 'for...of is the only loop; iterate the items with for...of.';
const promiseChainMessage = `Use async/await (with try/catch) instead of promise chains, and Promise.all with a limiter for concurrent work.${SYNTAX_EXCEPTION_HINT}`;

export const loopSelectors = [
  { selector: 'ForStatement', message: loopMessage },
  { selector: 'ForInStatement', message: loopMessage },
  { selector: 'WhileStatement', message: loopMessage },
  { selector: 'DoWhileStatement', message: loopMessage },
];

function testLoopSelectors(): { selector: string; message: string }[] {
  const message = `for...of is the only loop; iterate the items with for...of, or ${projectRunnerVocabulary().eachCase}.`;
  return loopSelectors.map(({ selector }) => ({ selector, message }));
}

const COLLECTION_QUERIES =
  '/^(findJSXElements|findJSXElementsByModuleName|findVariableDeclarators|closest|closestScope)$/';
function collectionCall(path: string): string[] {
  return [
    `[${path}.callee.property.name=${COLLECTION_QUERIES}]`,
    `[${path}.callee.property.name='find'][${path}.arguments.0.type='MemberExpression']`,
  ];
}

const JSCODESHIFT_COLLECTIONS = [
  ...collectionCall('callee.object'),
  "[callee.object.callee.name='j']",
  ...collectionCall('callee.object.callee.object').map(
    (selector) => `[callee.object.callee.property.name='filter']${selector}`,
  ),
].join(', ');

export const forEachSelectors = [
  {
    selector: `CallExpression[callee.property.name='forEach']:not(${JSCODESHIFT_COLLECTIONS})`,
    message: 'Use a for...of loop instead of forEach.',
  },
];

const promiseChainSelectors = [
  {
    selector: 'CallExpression[callee.property.name=/^(then|catch|finally)$/]',
    message: promiseChainMessage,
  },
];

const promiseMisuseSelectors = [
  {
    selector:
      "ExpressionStatement > AwaitExpression > CallExpression[callee.object.name='Promise'][callee.property.name='allSettled']",
    message:
      'Promise.allSettled with its result dropped hides every rejection. Read the results and handle the rejected ones, or use Promise.all to fail on the first rejection.',
  },
  {
    selector: `NewExpression[callee.name='Promise'] > ArrowFunctionExpression[body.type='CallExpression'][body.callee.name='resolve'], NewExpression[callee.name='Promise'] > :matches(ArrowFunctionExpression, FunctionExpression) > BlockStatement[body.length=1] > ExpressionStatement > CallExpression[callee.name='resolve']`,
    message:
      'Do not wrap a value in `new Promise`. Return it from an async function, or use `Promise.resolve(value)`; `new Promise` is for callback APIs.',
  },
];

export const controlFlowSelectors = [
  ...loopSelectors,
  ...forEachSelectors,
  ...promiseMisuseSelectors,
];

export function testControlFlowSelectors(): { selector: string; message: string }[] {
  return [...testLoopSelectors(), ...forEachSelectors];
}

export const promiseChainRule: Linter.RulesRecord = {
  'nitpicker/no-promise-chain': ['error', ...promiseChainSelectors],
};

export const controlFlowRules: Linter.RulesRecord = {
  eqeqeq: ['error', 'always'],
  ...promiseChainRule,
};

export const controlFlowTypedRules: Linter.RulesRecord = {
  '@typescript-eslint/no-floating-promises': 'error',
  '@typescript-eslint/prefer-find': 'error',
  '@typescript-eslint/prefer-includes': 'error',
};
