import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../../cli.mts';
import { commit } from '../../diff/git/test-support/git-repository.mts';
import { newFindings, usePythonFixtures } from './test-support/python-cli-harness.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { linkSentence } from '../../../shared/messages/test-support/link-sentence.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import { loadLanguages } from '../../languages/language-table.mts';

await loadLanguages(['python']);

const { pythonRepository, run } = usePythonFixtures(nitpickerCli);

const BROKEN_CONTRACT = [
  'Layers BROKEN',
  '',
  'Contracts: 0 kept, 1 broken.',
  '',
  'Broken contracts',
  '----------------',
  '',
  'Layers',
  '------',
  '',
  'demo is not allowed to import demo.b:',
  '',
  '- demo.a -> demo.b (l.4)',
  '',
].join('\n');

describe('nitpicker with "preset": "python" and its architecture checks', () => {
  it('fails when a new import makes a stable package depend on a less stable one', async () => {
    const modules = Object.fromEntries(
      [
        'base/__init__',
        'base/core',
        'feature/__init__',
        'feature/a',
        'feature/b',
        'other/__init__',
        'other/o',
      ].map((name) => [`src/${name}.py`, '']),
    );
    const root = pythonRepository({
      ...modules,
      'src/feature/a.py': 'from base import core\n',
      'src/feature/b.py': 'from base import core\n',
      'src/other/o.py': 'from feature import a\n',
    });
    expect((await run(root)).exitCode).toBe(0);
    writeFiles(root, { 'src/base/core.py': 'from other import o\n' });
    commit(root, 'depend on the volatile package');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(newFindings(result, 'stability-direction')).toEqual([
      {
        tool: 'coupling',
        rule: 'stability-direction',
        path: 'src/base/__init__.py',
        identity: 'package-edge:base->other',
        message:
          'base depends on less stable package other. Depend on an abstraction in a more stable package instead. If this is intended, add {"rule":"stability-direction","paths":["src/base/__init__.py"],"reason":"..."} to "python.exceptions" in nitpicker.config.json.',
        exception: { rule: 'stability-direction', paths: ['src/base/__init__.py'], reason: '...' },
        exceptionList: 'python.exceptions',
        classification: 'enforceable',
      },
    ]);
  });
  it('fails on a new broken import-linter contract when the project has contracts', async () => {
    const root = pythonRepository({
      '.importlinter': '[importlinter]\nroot_package = demo\n',
      'lint-imports.txt': 'Contracts: 1 kept, 0 broken.\n',
    });
    writeFiles(root, { 'lint-imports.txt': BROKEN_CONTRACT });
    commit(root, 'break the contract');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(newFindings(result, 'contract-broken')).toEqual([
      {
        tool: 'import-linter',
        rule: 'contract-broken',
        path: 'src/demo/a.py',
        identity: 'contract:Layers:demo.a -> demo.b',
        message:
          'Import contract "Layers" is broken: demo.a -> demo.b. Remove the import. If this is intended, add {"rule":"contract-broken","paths":["src/demo/a.py"],"reason":"..."} to "python.exceptions" in nitpicker.config.json.',
        exception: { rule: 'contract-broken', paths: ['src/demo/a.py'], reason: '...' },
        exceptionList: 'python.exceptions',
        classification: 'enforceable',
        location: { line: 4 },
        enclosingFunction: { name: 'value', startLine: 4, endLine: 5 },
      },
    ]);
  });
  it('skips import-linter when the config turns it off', async () => {
    const root = pythonRepository({
      '.importlinter': '[importlinter]\nroot_package = demo\n',
      'nitpicker.config.json': '{ "preset": "python", "python": { "importLinter": false } }\n',
    });
    writeFiles(root, { 'lint-imports.txt': BROKEN_CONTRACT });
    commit(root, 'break the contract');

    expect((await run(root)).exitCode).toBe(0);
  });
  it('reports an import-linter run that checked nothing as a tool error', async () => {
    const root = pythonRepository({ '.importlinter': '[importlinter]\nroot_package = demo\n' });
    writeFiles(root, { 'lint-imports.txt': 'Could not find .importlinter.\n' });
    commit(root, 'make the tool fail');

    const result = await run(root);

    expect(result.exitCode).toBe(2);
    expect(result.json('tool-errors.json')).toEqual([
      {
        tool: 'python',
        snapshot: 'head',
        rule: 'import-linter-failed',
        path: '.',
        message: `lint-imports could not check the contracts:\nCould not find .importlinter.\n${linkSentence('pythonToolFails')}`,
      },
    ]);
  });
  it('fails on a new package cycle and a new import of a package the project does not list', async () => {
    const root = pythonRepository({
      'src/orders/__init__.py': '',
      'src/orders/service.py': 'from billing import invoice\n',
      'src/billing/__init__.py': '',
      'src/billing/invoice.py': '',
      'pyproject.toml': '[project]\nname = "demo"\nversion = "0.1.0"\ndependencies = []\n',
      'distributions.json': JSON.stringify({
        python: [3, 12],
        stdlib: [],
        modules: { yaml: ['PyYAML'] },
        entryPoints: [],
        optional: {},
        references: [],
      }),
    });
    expect((await run(root)).exitCode).toBe(0);
    writeFiles(root, {
      'src/billing/invoice.py': 'from orders import service\nfrom yaml import safe_load\n',
    });
    commit(root, 'import back and add yaml');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(newFindings(result, 'package-cycle').map((entry) => fieldOf(entry, 'path'))).toEqual([
      'src/billing/__init__.py',
      'src/orders/__init__.py',
    ]);
    expect(newFindings(result, 'unlisted-dependency')).toEqual([
      {
        tool: 'dependencies',
        rule: 'unlisted-dependency',
        path: 'src/billing/invoice.py',
        identity: 'unlisted:pyyaml',
        message:
          'Package pyyaml is imported (as yaml) but not listed in pyproject.toml. Add it to the project dependencies (a dev dependency group for tests and tooling). If this is intended, add {"rule":"unlisted-dependency","paths":["src/billing/invoice.py"],"reason":"..."} to "python.exceptions" in nitpicker.config.json.',
        exception: {
          rule: 'unlisted-dependency',
          paths: ['src/billing/invoice.py'],
          reason: '...',
        },
        exceptionList: 'python.exceptions',
        classification: 'enforceable',
      },
    ]);
  });
  it('fails on a new import of a module that does not exist', async () => {
    const root = pythonRepository({
      'src/billing/__init__.py': '',
      'src/billing/invoice.py': '',
      'pyproject.toml': '[project]\nname = "demo"\nversion = "0.1.0"\ndependencies = []\n',
      'distributions.json': JSON.stringify({
        python: [3, 12],
        stdlib: ['os'],
        modules: {},
        entryPoints: [],
        optional: {},
        references: [],
        importable: [],
      }),
    });
    expect((await run(root)).exitCode).toBe(0);
    writeFiles(root, { 'src/billing/invoice.py': 'import os\nfrom billing.taxes import rate\n' });
    commit(root, 'import a module that was never written');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(newFindings(result, 'unresolved-import')).toEqual([
      {
        tool: 'dependencies',
        rule: 'unresolved-import',
        path: 'src/billing/invoice.py',
        identity: 'unresolved:billing.taxes',
        location: { line: 2 },
        message:
          'Import billing.taxes resolves to no module or package. Fix the module name, or install the package and list it in pyproject.toml. If this is intended, add {"rule":"unresolved-import","paths":["src/billing/invoice.py"],"reason":"..."} to "python.exceptions" in nitpicker.config.json.',
        exception: {
          rule: 'unresolved-import',
          paths: ['src/billing/invoice.py'],
          reason: '...',
        },
        exceptionList: 'python.exceptions',
        classification: 'enforceable',
      },
    ]);
  });
});
