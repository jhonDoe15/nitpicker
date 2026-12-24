import { cases, typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-prefix-without-boundary.mts';

const ruleTester = typescriptRuleTester();

function prefixed(codes: readonly string[]) {
  return codes.map((code) => ({ code, errors: [{ messageId: 'prefix' as const }] }));
}

function built(value: string): string {
  return `const dir = ${value}; if (filePath.startsWith(dir)) {}`;
}

ruleTester.run('no-prefix-without-boundary built prefixes', rule, {
  valid: cases([
    built("path.join(root, '/')"),
    built("root.concat('/')"),
    built('withTrailingSlash(root)'),
    built('`${root}${path.sep}`'),
    built('a + (b + (c + (d + (e + (f + (g + (h + i)))))))'),
    built("root || './'"),
    "let dir; dir = root + '/'; if (filePath.startsWith(dir)) {}",
    "const roots = ['a/', 'b/']; roots.some((dir) => filePath.startsWith(dir));",
    "['a/', 'b/'].some((v1) => [v1].some((v2) => [v2, 'c/'].some((v3) => [v3].some((v4) => [v4].some((dir) => filePath.startsWith(dir))))));",
    "const roots = names.map((name) => name + '/'); roots.some((dir) => filePath.startsWith(dir));",
    'if (filePath.startsWith(_)) {}',
    'if (filePath.startsWith(options[0])) {}',
    'const ok = base === pathname || pathname.startsWith(base);',
    "if (pathname.startsWith(base) && base['startsWith']('/') && base.length < pathname.length) {}",
  ]),
  invalid: prefixed([
    built("path.join(root, 'src')"),
    built('path.join()'),
    built('compute(root)'),
    built('`${root}x`'),
    built('`${root}/${name}`'),
    "const roots = ['a', 'b']; roots.some((dir) => filePath.startsWith(dir));",
    "['a/', 'b'].some((v1) => [v1].some((v2) => [v2].some((v3) => [v3].some((v4) => [v4].some((dir) => filePath.startsWith(dir))))));",
    'const roots = [...names]; roots.some((dir) => filePath.startsWith(dir));',
    'const roots = names.map((name) => { return name; }); roots.some((dir) => filePath.startsWith(dir));',
    'const roots = []; roots.some((dir) => filePath.startsWith(dir));',
    'const ok = ready ? pathname.startsWith(base) : false;',
    "if (pathname.startsWith(base) && base['startsWith']('/')) {}",
    'if (pathname.startsWith(base) && pathname.trim()) {}',
    "if (pathname.startsWith(base) && pathname.includes('x')) {}",
    "if (pathname.startsWith(base) && pathname.includes(base + 'x')) {}",
  ]),
});
