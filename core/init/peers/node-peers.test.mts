import { createRequire } from 'node:module';
import { describe, expect, it } from 'vitest';
import { fieldOf, textOf } from '../../../shared/values/readers.mts';
import { packageVersion } from '../../help/package-version.mts';
import { useProjects } from '../test-support/projects.mts';
import { javascriptApiPin, typescriptPin } from '../test-support/typescript-pin.mts';
import {
  assertTypeScriptNode,
  missingNodePeers,
  nodePeerNeeds,
  requiredNodePeers,
  vitestPeers,
} from './node-peers.mts';
import { lowestClause } from './peer-pins.mts';

const project = useProjects();
const NITPICKER = `nitpicker@${textOf(packageVersion())}`;
const TYPESCRIPT = typescriptPin();
const ALL_VITEST_PEERS = [NITPICKER, TYPESCRIPT, '@types/node', 'vitest', '@vitest/coverage-v8'];

function addedPeers(...arguments_: Parameters<typeof missingNodePeers>): readonly string[] {
  return missingNodePeers(...arguments_).add;
}

function installed(name: string, version = '1.0.0') {
  return { [`node_modules/${name}/package.json`]: JSON.stringify({ name, version }) };
}

describe('required Node peers', () => {
  it.each([
    ['vitest', ['vitest', '@vitest/coverage-v8']],
    ['jest', ['jest']],
    ['mocha', ['mocha']],
    ['node', []],
    [undefined, []],
  ])('adds the %s runner packages to the common ones', (runner, extra) => {
    expect(requiredNodePeers(runner)).toEqual(['nitpicker', 'typescript', '@types/node', ...extra]);
  });
});

describe('missing Node peers', () => {
  it('lists everything for a bare package', () => {
    expect(addedPeers(project({ 'package.json': '{}' }), 'vitest')).toEqual(ALL_VITEST_PEERS);
  });

  it('lists everything when there is no package.json', () => {
    expect(addedPeers(project({}), 'vitest')).toEqual(ALL_VITEST_PEERS);
  });

  it.each(['dependencies', 'devDependencies', 'optionalDependencies'])(
    'skips what %s declares',
    (field) => {
      const root = project({ 'package.json': JSON.stringify({ [field]: { typescript: '^6' } }) });

      expect(addedPeers(root, 'vitest')).toEqual(
        ALL_VITEST_PEERS.filter((name) => name !== TYPESCRIPT),
      );
    },
  );

  it('does not count a peer dependency as installed', () => {
    const root = project({ 'package.json': '{"peerDependencies":{"typescript":"^6"}}' });

    expect(addedPeers(root, 'node')).toEqual([NITPICKER, TYPESCRIPT, '@types/node']);
  });

  it('skips what node_modules already holds, also in a parent folder', () => {
    const root = project({ ...installed('typescript', '6.0.3'), 'web/package.json': '{}' });

    expect(addedPeers(`${root}/web`, 'node')).toEqual([NITPICKER, '@types/node']);
  });

  it('asks only for the packages of the runner the project uses', () => {
    const root = project({
      'package.json': JSON.stringify({
        devDependencies: { nitpicker: '1', typescript: '6', '@types/node': '25' },
      }),
    });

    expect(addedPeers(root, 'jest')).toEqual(['jest']);
    expect(addedPeers(root, 'mocha')).toEqual(['mocha']);
    expect(addedPeers(root, 'node')).toEqual([]);
    expect(addedPeers(root, 'vitest')).toEqual(['vitest', '@vitest/coverage-v8']);
  });

  it('pins the coverage package to the Vitest version that is installed', () => {
    const root = project({
      'package.json': JSON.stringify({ devDependencies: { nitpicker: '1', typescript: '6' } }),
      ...installed('vitest', '4.1.11'),
      ...installed('@types/node', '25.6.0'),
    });

    expect(addedPeers(root, 'vitest')).toEqual(['@vitest/coverage-v8@4.1.11']);
  });

  it('leaves a coverage package that is present alone', () => {
    const root = project({
      'package.json': JSON.stringify({
        devDependencies: {
          nitpicker: '1',
          typescript: '6',
          '@types/node': '25',
          vitest: '4',
          '@vitest/coverage-v8': '4',
        },
      }),
    });

    expect(addedPeers(root, 'vitest')).toEqual([]);
  });

  it.each([
    ['an installed TypeScript 4.7', installed('typescript', '4.7.4')],
    [
      'a declared TypeScript 4.7',
      { 'package.json': '{"devDependencies":{"typescript":"~4.7.2"}}' },
    ],
  ])('asks for TypeScript again over %s, older than nitpicker reads', (_name, files) => {
    expect(addedPeers(project(files), 'node')).toEqual([NITPICKER, TYPESCRIPT, '@types/node']);
  });

  it.each([
    ['an installed TypeScript 5.7', installed('typescript', '5.7.3')],
    [
      'a declared TypeScript 5.8',
      { 'package.json': '{"devDependencies":{"typescript":"~5.8.2"}}' },
    ],
    ['a declared TypeScript 6', { 'package.json': '{"devDependencies":{"typescript":"6.0.3"}}' }],
    ['an installed TypeScript 7', installed('typescript', '7.0.2')],
    ['a declared TypeScript 7', { 'package.json': '{"devDependencies":{"typescript":"^7.0.0"}}' }],
    [
      'a declared latest TypeScript',
      { 'package.json': '{"devDependencies":{"typescript":"latest"}}' },
    ],
  ])('takes %s as present', (_name, files) => {
    expect(addedPeers(project(files), 'node')).toEqual([NITPICKER, '@types/node']);
  });

  it.each([
    ['22.14.0', [NITPICKER, 'typescript@^6 <6.1.0', '@types/node']],
    ['22.19.0', [NITPICKER, '@types/node']],
  ])('counts TypeScript 5.6 as too old only on Node.js %s without the redirect', (node, added) => {
    const root = project(installed('typescript', '5.6.3'));

    expect(addedPeers(root, 'node', node)).toEqual(added);
  });

  it('judges the installed TypeScript over the declared range', () => {
    const root = project({
      'package.json': '{"devDependencies":{"typescript":"^6"}}',
      ...installed('typescript', '4.7.4'),
    });

    expect(addedPeers(root, 'node')).toEqual([NITPICKER, TYPESCRIPT, '@types/node']);
  });
});

describe('Node peer needs', () => {
  const NAMES = ['typescript', 'vitest', '@vitest/coverage-v8'];

  it('separates peers package.json declares from peers it lacks', () => {
    const root = project({
      'package.json': '{"devDependencies":{"typescript":"^6","vitest":"^4.1.11"}}',
    });

    expect(nodePeerNeeds(root, NAMES)).toEqual({
      add: ['@vitest/coverage-v8'],
      uninstalled: ['typescript', 'vitest'],
      absent: NAMES,
      outdated: [],
      blockers: [],
    });
  });

  it('asks for nothing when every peer is installed with a supported version', () => {
    const root = project({
      ...installed('typescript', '6.0.3'),
      ...installed('vitest', '4.1.11'),
      ...installed('@vitest/coverage-v8', '4.1.11'),
    });

    expect(nodePeerNeeds(root, NAMES)).toEqual({
      add: [],
      uninstalled: [],
      absent: [],
      outdated: [],
      blockers: [],
    });
  });

  it('asks again for an installed peer older than nitpicker supports, naming the supported range', () => {
    const root = project({
      'package.json': '{"devDependencies":{"vitest":"^3.1.0","@vitest/coverage-v8":"^3.1.0"}}',
      ...installed('typescript', '6.0.3'),
      ...installed('vitest', '3.1.4'),
      ...installed('@vitest/coverage-v8', '3.1.4'),
    });

    expect(nodePeerNeeds(root, NAMES)).toEqual({
      add: ['vitest@^3.2.0', '@vitest/coverage-v8@^3.2.0'],
      uninstalled: [],
      absent: [],
      outdated: [
        { name: 'vitest', installed: '3.1.4', range: '^3.2.0 || ^4.1.11 || ^5.0.0' },
        { name: '@vitest/coverage-v8', installed: '3.1.4', range: '^3.2.0 || ^4.1.11 || ^5.0.0' },
      ],
      blockers: [],
    });
  });

  it.each([
    ['a declared range that admits a supported version', '^3.2', []],
    ['a declared range below the supported one', '~3.1.5', ['vitest@^3.2.0']],
    ['a workspace protocol range', 'workspace:^1.2.3', []],
    ['an npm alias below the supported range', 'npm:vitest@^3.1.0', ['vitest@^3.2.0']],
  ])('judges %s by its major and minor version', (_name, range, add) => {
    const root = project({
      'package.json': JSON.stringify({ devDependencies: { vitest: range } }),
    });

    expect(nodePeerNeeds(root, ['vitest']).add).toEqual(add);
  });
});

describe('TypeScript 7 on an older Node.js', () => {
  it.each([
    ['installed', installed('typescript', '7.0.2'), '7.0.2 installed'],
    [
      'declared',
      { 'package.json': '{"devDependencies":{"typescript":"^7.0.0"}}' },
      '^7.0.0 declared',
    ],
  ])('stops init when TypeScript 7 is %s and Node.js is below 22.19', (_name, files, found) => {
    expect(() => {
      assertTypeScriptNode(project(files), '22.18.1');
    }).toThrow(
      `This project uses TypeScript 7 (${found}). nitpicker reads a TypeScript 7 project through its own TypeScript 6 API, which needs Node.js 22.19 or newer, and this is Node.js 22.18.1. Install Node.js 22.19 or newer, or use TypeScript 6 (${javascriptApiPin()}), and run nitpicker init again.`,
    );
  });

  it.each([
    ['TypeScript 7 on Node.js 22.19', installed('typescript', '7.0.2'), '22.19.0'],
    ['TypeScript 6 on Node.js 22.18', installed('typescript', '6.0.3'), '22.18.1'],
    ['no TypeScript on Node.js 22.18', { 'package.json': '{}' }, '22.18.1'],
    [
      'a declared latest TypeScript on Node.js 22.18',
      { 'package.json': '{"devDependencies":{"typescript":"latest"}}' },
      '22.18.1',
    ],
  ])('lets %s through', (_name, files, nodeVersion) => {
    expect(() => {
      assertTypeScriptNode(project(files), nodeVersion);
    }).not.toThrow();
  });

  it('judges the installed TypeScript over the declared range', () => {
    const root = project({
      'package.json': '{"devDependencies":{"typescript":"^7.0.0"}}',
      ...installed('typescript', '6.0.3'),
    });

    expect(() => {
      assertTypeScriptNode(root, '22.18.1');
    }).not.toThrow();
  });

  it('asks for TypeScript 6 when Node.js is too old for the TypeScript 7 that plain typescript installs', () => {
    expect(addedPeers(project({ 'package.json': '{}' }), 'node', '22.18.1')).toEqual([
      NITPICKER,
      javascriptApiPin(),
      '@types/node',
    ]);
  });
});

describe('the Vite ranges of the Vitest majors', () => {
  it('keep the known ones when the installed Vitest names no Vite peer', () => {
    expect(Object.keys(vitestPeers({ version: '9.0.0' })).map(Number)).toEqual([3, 4, 5]);
  });

  it('come from the installed Vitest for its own major', () => {
    const own: unknown = createRequire(import.meta.url)('vitest/package.json');
    const major = Number(textOf(fieldOf(own, 'version')).split('.')[0]);

    expect(vitestPeers()[major]).toEqual({
      vite: fieldOf(fieldOf(own, 'peerDependencies'), 'vite'),
    });
  });

  it('keep a constant row for the other majors', () => {
    expect(Object.keys(vitestPeers()).map(Number)).toEqual([3, 4, 5]);
  });
});

describe('the lowest clause of a supported range', () => {
  it.each([
    ['^4.1.11 || ^5.0.0', '^4.1.11'],
    ['>=5.7', '^5.7'],
    ['>= 20', '^20'],
    ['>=1.2 <3', '>=1.2 <3'],
    ['>=1.2 <3 || ^4', '>=1.2 <3'],
    ['', undefined],
  ])('takes %j as %j', (range, clause) => {
    expect(lowestClause(range)).toBe(clause);
  });
});

describe('a Vite that is declared but not installed', () => {
  it('blocks a new Vitest when no supported Vitest can run with it', () => {
    const root = project({ 'package.json': '{"devDependencies":{"vite":"^4.0.0"}}' });

    expect(nodePeerNeeds(root, ['vitest']).add).toEqual([]);
    expect(nodePeerNeeds(root, ['vitest']).blockers).toHaveLength(1);
    expect(nodePeerNeeds(project(installed('vite', '4.0.0')), ['vitest']).blockers).toHaveLength(1);
  });
});
