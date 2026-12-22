import { existsSync, symlinkSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { commit, useGitFixtures } from '../test-support/git-repository.mts';
import { commitOf } from './base-ref.mts';
import { runGit } from './command.mts';
import { addTemporaryWorktree, isSparseWorktree } from './worktree.mts';

const { createGitRepository } = useGitFixtures();

const ORDERS = 'services/orders';

/**
 * Commits links into a split repository and checks it out with the cone (the orders folder unless
 * given) handed in directly, as if the cone prediction had missed every link.
 */
function checkedOutWithLinks(links: Readonly<Record<string, string>>, cone = [ORDERS]) {
  const repository = createGitRepository({
    'README.md': 'top\n',
    'services/orders/settings.gradle': "include 'api'\n",
    'services/orders/api/src/Order.java': 'class Order {}\n',
    'tools/lint/Rule.java': 'class Rule {}\n',
  });
  for (const [link, target] of Object.entries(links)) {
    symlinkSync(target, path.join(repository.root, link));
  }
  commit(repository.root, 'links');
  const worktree = addTemporaryWorktree(repository.root, {
    commitSha: commitOf(repository.root, 'HEAD') ?? '',
    directoryName: 'head',
    cone,
  });
  const root = worktree.worktreeRoot;
  const seen = {
    sparse: isSparseWorktree(root),
    resolved: Object.keys(links).map((link) => existsSync(path.join(root, link))),
    status: runGit(root, ['status', '--porcelain']),
  };
  worktree.remove();
  return seen;
}

describe('the links of a sparse head checkout', () => {
  it('redoes the checkout in full when a link in the cone reaches a file the cone left out', () => {
    expect(checkedOutWithLinks({ 'services/orders/lint': '../../tools/lint' })).toEqual({
      sparse: false,
      resolved: [true],
      status: '',
    });
  });

  it('redoes the checkout in full for a link beside a parent folder that the cone cuts off', () => {
    expect(checkedOutWithLinks({ 'rule.java': 'tools/lint/Rule.java' })).toEqual({
      sparse: false,
      resolved: [true],
      status: '',
    });
  });

  it('keeps the cone for links out of the repository, which resolve the same in full', () => {
    expect(
      checkedOutWithLinks({
        'services/orders/up': '../../..',
        'services/orders/opt': '/opt/shared',
        'shared-lib': '/usr/lib',
      }).sparse,
    ).toBe(true);
  });

  it('redoes the checkout in full for a link to a folder above the cone or to the root', () => {
    expect(checkedOutWithLinks({ 'services/orders/up': '..' })).toEqual({
      sparse: false,
      resolved: [true],
      status: '',
    });
    expect(checkedOutWithLinks({ 'services/orders/top': '../..' }).sparse).toBe(false);
    expect(checkedOutWithLinks({ 'top-level': '.' }).sparse).toBe(false);
  });

  it('keeps the cone for links to the cone folder itself or to a folder inside it', () => {
    expect(
      checkedOutWithLinks({ 'services/orders/self': '.', 'services/orders/api/up': '..' }),
    ).toEqual({ sparse: true, resolved: [true, true], status: '' });
    expect(
      checkedOutWithLinks({ 'services/orders/api/src/up': '..' }, [
        ORDERS,
        'services/orders/api/src',
      ]).sparse,
    ).toBe(true);
  });

  it('keeps the cone for a link loop but not for a chain that ends outside the cone', () => {
    expect(
      checkedOutWithLinks({ 'services/orders/one': 'two', 'services/orders/two': 'one' }),
    ).toEqual({ sparse: true, resolved: [false, false], status: '' });
    expect(
      checkedOutWithLinks({ 'services/orders/one': 'two', 'services/orders/two': '../../tools' }),
    ).toEqual({ sparse: false, resolved: [true, true], status: '' });
  });

  it('falls back to a full checkout when the links cannot be read, not to a failed add', () => {
    const inCone = { 'services/orders/api/order': 'src/Order.java' };

    expect(checkedOutWithLinks(inCone, ['services/absent'])).toEqual({
      sparse: false,
      resolved: [true],
      status: '',
    });
    expect(checkedOutWithLinks(inCone).sparse).toBe(true);
  });

  it('keeps the cone for links that stay in it or that dangle in the commit as well', () => {
    expect(
      checkedOutWithLinks({
        'services/orders/api/order': 'src/Order.java',
        'services/orders/gone': 'api/src/Gone.java',
        'services/orders/tools': '../../tools/absent',
      }),
    ).toEqual({ sparse: true, resolved: [true, false, false], status: '' });
  });
});
