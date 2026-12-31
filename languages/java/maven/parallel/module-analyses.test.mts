import { describe, expect, it } from 'vitest';
import { runAnalyses, type Together } from './module-analyses.mts';

function recorded() {
  const steps: string[] = [];
  function moduleNamed(name: string, failure?: string) {
    return ({ besideModules }: Together) => {
      steps.push(`prepare ${name}${besideModules ? ' beside others' : ''}`);
      return {
        tasks: ['pmd', 'format'].map((tool) => ({
          run: () => {
            steps.push(`${tool} ${name}`);
          },
          url: '',
          name: tool,
          options: {},
        })),
        finish: () => {
          steps.push(`finish ${name}`);
          return failure;
        },
      };
    };
  }
  return { steps, modules: [moduleNamed('a', 'tests of a failed'), moduleNamed('b')] };
}

const spawn = () => {
  throw new Error('no tool here starts a process');
};

describe('runAnalyses', () => {
  it('hands the tools of every module of a quick run to one pool', () => {
    const { steps, modules } = recorded();

    expect(runAnalyses(modules, { quick: true, spawn })).toEqual(['tests of a failed']);
    expect(steps).toEqual([
      ...['prepare a beside others', 'prepare b beside others'],
      ...['pmd a', 'format a', 'pmd b', 'format b'],
      ...['finish a', 'finish b'],
    ]);
  });

  it('checks one module after the other in a full run, whose tools share cores and memory with PIT', () => {
    const { steps, modules } = recorded();

    expect(runAnalyses(modules, { quick: false, spawn })).toEqual(['tests of a failed']);
    expect(steps).toEqual([
      ...['prepare a', 'pmd a', 'format a', 'finish a'],
      ...['prepare b', 'pmd b', 'format b', 'finish b'],
    ]);
  });
});
