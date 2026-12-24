import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { handlerParameters } from './handler-parameters.mts';
import { isLookup } from './lookup-calls.mts';
import { untrimmedRequestTextProblems } from './untrimmed-request-text.mts';

const { temporaryRoot } = useGitFixtures();

function reported(file: string, lines: readonly string[]): string[] {
  const root = temporaryRoot('nitpicker-request-handlers-');
  const directory = path.join(root, 'src/main', file.endsWith('.kt') ? 'kotlin' : 'java');
  mkdirSync(directory, { recursive: true });
  writeFileSync(path.join(directory, file), lines.join('\n'));
  return untrimmedRequestTextProblems(root, ['src/main/java', 'src/main/kotlin']).map(
    ({ key }) => key,
  );
}

describe('request text reaching a lookup', () => {
  it('reads Kotlin expression handlers up to the next declaration or the end of the file', () => {
    expect(
      reported('Users.kt', [
        '@RestController',
        'class Users(private val users: UserRepository) {',
        '  @GetMapping("/a")',
        '  @ResponseBody',
        '  fun first(@RequestParam name: String) = users.findByName(name)',
        '  @GetMapping("/b")',
        '  fun second(@RequestParam title: String) = users.findByTitle(title).map { it }',
        '  @GetMapping("/c")',
        '  fun last(@RequestParam city: String) = users.findByCity(city)',
      ]),
    ).toEqual(['first.name', 'second.title', 'last.city']);
  });

  it('skips path variables, unreadable parameters and handlers without a body', () => {
    expect(
      reported('Users.java', [
        '@RestController',
        'class Users {',
        '  @GetMapping("/{name}")',
        '  User one(@PathVariable String name, int[][] grid, @RequestParam String q) {',
        '    users.findByName(name);',
        '    return users.findByName(q);',
        '  }',
        '  @GetMapping("/x")',
        '  User declared(@RequestParam String x);',
        '}',
      ]),
    ).toEqual(['one.q']);
  });

  it('follows text into JDBC calls only on a JDBC receiver', () => {
    expect(
      reported('Users.java', [
        '@RestController',
        'class Users {',
        '  @GetMapping("/a")',
        '  int counted(@RequestParam String name) {',
        '    return jdbcTemplate.queryForObject(SQL, Integer.class, name);',
        '  }',
        '  @GetMapping("/b")',
        '  int sent(@RequestParam String name) {',
        '    return client.update(name);',
        '  }',
        '}',
      ]),
    ).toEqual(['counted.name']);
  });

  it('follows text through a helper unless the helper trims it', () => {
    expect(
      reported('Users.java', [
        '@RestController',
        'class Users {',
        '  @GetMapping("/a")',
        '  User raw(@RequestParam String name) { return search(name); }',
        '  @GetMapping("/b")',
        '  User clean(@RequestParam String name) { return trimmed(name); }',
        '  private User search(String text) { return users.findByName(text); }',
        '  private User trimmed(String text) {',
        '    return users.findByName(text.strip());',
        '  }',
        '}',
      ]),
    ).toEqual(['raw.name']);
  });

  it('stops following a helper that calls itself', () => {
    expect(
      reported('Users.java', [
        '@RestController',
        'class Users {',
        '  @GetMapping("/a")',
        '  User raw(@RequestParam String name) { return search(name); }',
        '  private User search(String text) { return search(text); }',
        '}',
      ]),
    ).toEqual([]);
  });
});

describe('request handler reading', () => {
  it('finds no parameters on a mapping that no function follows', () => {
    expect([
      handlerParameters('@RequestMapping\nclass Users', false),
      handlerParameters('@RequestMapping\nrecord Page<T>(String name) {}', false),
    ]).toEqual([[], []]);
  });

  it('treats a value that no call receives as no lookup', () => {
    expect(isLookup(undefined, new Map())).toBe(false);
  });
});
