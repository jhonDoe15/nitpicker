import { cases, typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { inLoop, onceFor } from '../false-positives/test-support/loop-cases.mts';
import { rule } from '../no-io-in-loop.mts';

const query = 'const row = await repository.findById(id);';

function nested(statement: string) {
  return `outer: for (const group of groups) { for (const id of group) { ${statement} } }`;
}

function run(code: string) {
  return `async function run(ids) { ${code} }`;
}

function leaving(statement: string) {
  return run(inLoop(`if (id.open) { ${statement} }`));
}

typescriptRuleTester().run('no-io-in-loop in a branch that leaves the loop', rule, {
  valid: cases([
    leaving(`${query} return row;`),
    leaving('return repository.findById(id);'),
    leaving(`${query} throw new Error(row.name);`),
    leaving(`${query} log(row); break;`),
    leaving(`${query} if (row) { return row; } else { return undefined; }`),
    leaving(`${query} if (row) { log(row); } return row;`),
    leaving(`${query} { return row; }`),
    leaving(`${query} for (const part of row.parts) { if (part) { continue; } } return row;`),
    leaving(
      `try { ${query} return row; } catch (error) { throw new Error('x', { cause: error }); }`,
    ),
    run(inLoop('if (id.open) return repository.findById(id);')),
    run(inLoop(`switch (id.kind) { case 'a': ${query} return row; default: log(id); }`)),
    run(inLoop(`if (id.open) { switch (id.kind) { case 'a': ${query} break; } return id; }`)),
    run(`try { ${inLoop(`if (id.open) { ${query} throw row; }`)} } catch (error) { log(error); }`),
    run(nested(`if (id.open) { ${query} return row; }`)),
    run(nested(`if (id.open) { ${query} break outer; }`)),
    run(
      `for (const group of groups) { for (const id of group) { if (id) { ${query} break; } } break; }`,
    ),
    inLoop(`if (id.open) { ${query} break; }`),
    inLoop(`if (id.open) { ${query} throw row; }`),
    run(`await other(async () => { ${inLoop(`if (id.open) { ${query} return row; }`)} });`),
  ]),
  invalid: [
    leaving(query),
    leaving(`${query} continue;`),
    leaving(`${query} if (!row) { continue; } return row;`),
    leaving(`${query} if (row) { return row; }`),
    leaving(`${query} if (row) { return row; } else { log(row); }`),
    leaving(`${query} switch (row.kind) { case 'a': continue; } return row;`),
    leaving(`try { ${query} throw row; } catch (error) { log(error); }`),
    leaving(`try { ${query} return parse(row); } catch (error) { log(error); }`),
    leaving(`try { ${query} if (!row) { throw id; } break; } catch (error) { log(error); }`),
    run(inLoop('switch (id.kind) { case await repository.findById(id): return id; }')),
    run(
      `for (const group of groups) { await other(async () => { for (const id of group) { if (id) { ${query} return; } } }); }`,
    ),
    run(
      `for (const group of groups) { await other(async () => { for (const id of group) { if (id) { ${query} break; } } }); }`,
    ),
    run(inLoop('if (await repository.findById(id)) { return id; }')),
    run(inLoop(`${query} if (row.open) { return row; }`)),
    run(inLoop(`switch (id.kind) { case 'a': ${query} break; }`)),
    run(nested(`if (id.open) { ${query} break; }`)),
    run(nested(`if (id.open) { ${query} continue outer; }`)),
    run(`groups.forEach(async (ids) => { ${inLoop(`if (id.open) { ${query} return row; }`)} });`),
    run(`ids.map(async (id) => { if (id.open) { ${query} return row; } return id; });`),
  ].map((code) => onceFor(code)),
});
