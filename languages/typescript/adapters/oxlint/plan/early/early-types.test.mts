import { expect, it, vi } from 'vitest';
import { parseJson } from '../../../../../../shared/values/readers.mts';
import { announcedFiles, planWriter } from './early-types.mts';

function written(write: (writer: ReturnType<typeof planWriter>) => void): string[] {
  const texts: string[] = [];
  write(planWriter({ write: (text) => texts.push(text) }));
  return texts;
}

it('says how many files a plan with typed rules has before the plan is there', () => {
  const count = vi.fn(() => 12);
  const texts = written(({ usesTypes, end }) => {
    usesTypes(count);
    usesTypes(count);
    end({ groups: [] });
  });

  expect(count).toHaveBeenCalledOnce();
  expect(texts).toHaveLength(2);
  expect(announcedFiles(texts[0] ?? '')).toBe(12);
  expect(parseJson(texts.join(''))).toEqual({ typedFiles: 12, groups: [] });
});

it('announces nothing for a plan without typed rules', () => {
  const text = written(({ end }) => {
    end({ groups: [] });
  }).join('');

  expect(announcedFiles(text)).toBeUndefined();
  expect(parseJson(text)).toEqual({ typedFiles: 0, groups: [] });
});
