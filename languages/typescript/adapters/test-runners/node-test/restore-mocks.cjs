'use strict';

const nodeTest = process.getBuiltinModule('node:test');
const { pathToFileURL } = process.getBuiltinModule('node:url');

const PRELOAD_OPTIONS = new Set(['--require', '-r', '--import']);
const { IN_PROCESS_OPTION } = require('../../patterns/node-patterns.cjs');
const DOUBLE_FACTORIES = ['fn', 'method', 'getter', 'setter', 'property'];
const ownSpecifiers = new Set([__filename, pathToFileURL(__filename).href]);
const ANY_VALUE = new Error('a value of any type').cause;

function preloadedWithRequire(execArguments) {
  return execArguments.some(
    (argument, index) => argument === __filename && execArguments[index - 1] === '--require',
  );
}

function ownArgumentIndexes(execArguments) {
  return execArguments.flatMap((argument, index) => {
    if (ownSpecifiers.has(argument) && PRELOAD_OPTIONS.has(execArguments[index - 1])) {
      return [index - 1, index];
    }
    const [name, ...value] = argument.split('=');
    return PRELOAD_OPTIONS.has(name) && ownSpecifiers.has(value.join('=')) ? [index] : [];
  });
}

function withoutOwnPreload(execArguments) {
  const own = new Set(ownArgumentIndexes(execArguments));
  const kept = execArguments.filter((_argument, index) => !own.has(index));
  execArguments.length = 0;
  for (const argument of kept) {
    execArguments.push(argument);
  }
}

function newRecord() {
  return { active: false, doubles: [ANY_VALUE].slice(1) };
}

function callRestore(context, restore) {
  if (typeof restore === 'function') {
    Reflect.apply(restore, context, []);
  }
}

function restoreMockContext(context) {
  if (typeof context === 'function' || (typeof context === 'object' && context !== null)) {
    callRestore(context, Reflect.get(context, 'restore'));
  }
}

function restoreDouble(double) {
  if (typeof double === 'function' || (typeof double === 'object' && double !== null)) {
    restoreMockContext(Reflect.get(double, 'mock') ?? double);
  }
}

function recordFactory(mock, name, recorded) {
  const factory = Reflect.get(mock, name);
  if (typeof factory !== 'function') {
    return;
  }
  function remember(double) {
    if (recorded.active) {
      recorded.doubles.push(double);
    }
    return double;
  }
  const recording = new Proxy(factory, {
    apply: (target, thisArgument, replaced) =>
      remember(Reflect.apply(target, thisArgument, replaced)),
  });
  Reflect.set(mock, name, recording);
}

function registerRestore({ mock, beforeEach, afterEach } = nodeTest) {
  const recorded = newRecord();
  for (const name of DOUBLE_FACTORIES) {
    recordFactory(mock, name, recorded);
  }
  beforeEach(() => {
    recorded.active = true;
  });
  afterEach(() => {
    recorded.active = false;
    for (const double of recorded.doubles.splice(0).toReversed()) {
      restoreDouble(double);
    }
  });
}

function preload({
  execArguments = process.execArgv,
  environment = process.env,
  testApi = nodeTest,
  schedule = queueMicrotask,
} = {}) {
  const startsTestProcesses =
    execArguments.includes('--test') && (environment.NODE_TEST_CONTEXT ?? '') === '';
  if (IN_PROCESS_OPTION.test(execArguments.join(' '))) {
    schedule(() => {
      registerRestore(testApi);
    });
  } else if (!(startsTestProcesses && preloadedWithRequire(execArguments))) {
    registerRestore(testApi);
  }
  if (!startsTestProcesses) {
    withoutOwnPreload(execArguments);
  }
}

preload();

module.exports = { preload, registerRestore };
