import { describe, expect, it, vi } from 'vitest';
import { useGitFixtures } from '../../../../../core/fix/test-support/git-fixtures.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { extractionRecipe } from '../../recipes/extract/extract-recipe.mts';
import { applyRecipes } from '../test-support/apply-recipes.mts';
import { projectPayload } from '../project/project-payload.mts';
import { projectScriptRecipes } from '../project/project-recipes.mts';
import { scriptRecipes } from '../python-recipes.mts';
import { localRunScript, scriptEdits } from '../script-edits.mts';

const { createGitRepository } = useGitFixtures();
const finding = { tool: 'python-rules', rule: 'falsy-default', path: 'a.py', line: 1 };

describe('script recipes with a stubbed script', () => {
  it('keeps a move that names no target', () => {
    const recipes = scriptRecipes({
      runScript: () =>
        JSON.stringify({
          fixes: [{ finding, edits: [{ type: 'move', path: 'a.py' }] }],
          declines: [],
        }),
      optionsFor: () => ({}),
    });
    const falsy = recipes.filter(({ id }) => id === 'python-falsy-default');

    const planned = falsy[0]?.plan({
      files: [{ path: 'a.py', text: '' }],
      read: () => undefined,
      projectRoot: '/',
      accepts: () => true,
      inputs: {},
    });

    expect(planned).toEqual({
      fixes: [{ finding, edits: [{ type: 'move', path: 'a.py' }] }],
      notes: [],
    });
  });

  it('runs a failing script once and throws the same error each time', () => {
    const runScript = vi.fn(() => {
      throw new Error('boom');
    });
    const editsOf = scriptEdits({ runScript, optionsFor: () => ({}), rules: [] });
    const files = [{ path: 'a.py', text: '' }];

    expect(() => editsOf(files)).toThrow('boom');
    expect(() => editsOf(files)).toThrow('boom');
    expect(runScript).toHaveBeenCalledTimes(1);
  });

  it('reports that the script rejects its input', () => {
    expect(() => localRunScript('not json')).toThrow('python-fix-edits failed: ');
  });

  it('reports that there is no interpreter', () => {
    vi.stubEnv('PATH', '');

    expect(() => localRunScript('{}')).toThrow('python-fix-edits failed: spawnSync python');
    vi.unstubAllEnvs();
  });
});

describe('project recipes without their inputs', () => {
  it('leaves a file it cannot read out of the payload', () => {
    const { root } = createGitRepository({ 'keep.txt': '' });
    const payload = projectPayload({
      projectRoot: root,
      files: [{ path: 'a.py', text: '' }],
      read: () => undefined,
      accepts: () => true,
    });

    expect(payload).toEqual({ files: [], texts: [], targets: ['a.py'] });
  });

  it.each([
    ['nothing was recorded', {}],
    ['the record is empty', { pythonUnusedIgnores: {} }],
  ])('plans no unused ignore when %s', (_case, inputs) => {
    const runScript = vi.fn(() => '');
    const { outcome } = applyRecipes(
      { 'a.py': 'x = 1\n' },
      { recipes: projectScriptRecipes({ runScript, optionsFor: () => ({}) }).slice(-1), inputs },
    );

    expect([outcome.fixedFindings, runScript.mock.calls]).toEqual([[], []]);
  });
});

describe('a near duplicate that differs in nothing', () => {
  it('asks for an extraction with no holes', () => {
    const body = (name: string) =>
      [
        `def ${name}(order):`,
        '    total = 0',
        '    for line in order.lines:',
        '        price = line.price * line.quantity',
        '        total = total + price - line.discount',
        '    tax = total * order.rate',
        '    return total + tax',
        '',
      ].join('\n');
    const requests: string[] = [];
    const recipe = extractionRecipe(
      { id: 'whole', strategy: 'whole' },
      {
        runScript: (input) => {
          requests.push(input);
          return localRunScript(input);
        },
        optionsFor: () => ({}),
      },
    );

    recipe.plan({
      files: [{ path: 'a.py', text: `${body('first')}\n\n${body('second')}` }],
      read: () => undefined,
      projectRoot: '/',
      accepts: () => true,
      inputs: {},
    });

    const asked: unknown = JSON.parse(String(requests[1]));
    expect(listOf(fieldOf(asked, 'candidates')).map((one) => fieldOf(one, 'holes'))).toEqual([0]);
  });
});
