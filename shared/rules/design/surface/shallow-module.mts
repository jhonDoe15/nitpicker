import { DESIGN_RULE_IDS } from '../../../project-rules/design/design-rules.mts';
import type { Facts } from '../../facts/typed/fact-types.mts';
import { fieldOf, listOf, numberOr, textOf } from '../../../values/readers.mts';
import type { Finding } from '../../../values/findings.mts';
import type { DesignFinding } from '../typed/design-types.mts';

const RULE = DESIGN_RULE_IDS.shallowModule;

function count(row: unknown, field: string): string {
  return String(numberOr(fieldOf(row, field), 0));
}

function shownName(name: string, file: string): string {
  if (name === '') {
    return 'The default package';
  }
  if (name.endsWith('/')) {
    return `Folder \`${name.slice(0, -1)}\``;
  }
  return `${file.endsWith('.rs') ? 'Module' : 'Package'} \`${name}\``;
}

function shallowMessage(row: unknown): string {
  const name = textOf(fieldOf(row, 'package'));
  const file = textOf(fieldOf(row, 'file'));
  const body = /\.(?:java|rs)$/u.test(file) ? 'method' : 'function';
  return (
    `${shownName(name, file)} is a shallow module: its exported interface has ${count(row, 'interfaceMembers')} members ` +
    `(a cost of ${count(row, 'interface')}, one per member plus one per parameter) and only ` +
    `${count(row, 'implementation')} statements stand behind it (${count(row, 'depth')} per unit of cost). ` +
    `${count(row, 'thinBodies')} of its ${count(row, 'bodies')} ${body} bodies are one statement or less, and ` +
    `${count(row, 'passThroughs')} hand their parameters on unchanged, so callers learn an interface as large ` +
    'as the code it hides. Merge the layer into the one it forwards to, or move the work its callers do ' +
    'around these calls behind it.'
  );
}

export function shallowModuleFindings(facts: Facts, finding: DesignFinding): Finding[] {
  return listOf(facts['depth'])
    .filter((row) => fieldOf(row, 'shallow') === true)
    .flatMap((row) => {
      const name = textOf(fieldOf(row, 'package'));
      return finding({
        rule: RULE,
        path: textOf(fieldOf(row, 'file')),
        identity: `${RULE}:${name}`,
        symbol: name === '' ? undefined : name,
        line: numberOr(fieldOf(row, 'line'), 1),
        message: shallowMessage(row),
      });
    });
}
