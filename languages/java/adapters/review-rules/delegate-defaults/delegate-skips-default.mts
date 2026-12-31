import { listOf, textOf } from '../../../../../shared/values/readers.mts';
import { DELEGATE_SKIPS_DEFAULT_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { ruleReader } from '../engine-rows/rule-reader.mts';

function skipMessage(contract: string, delegate: string, missing: string): string {
  return (
    `This wrapper forwards \`${contract}\` methods to \`${delegate}\` but not the default ` +
    `${missing}, so those calls run the default and never reach the delegate; forward ` +
    `them, or override one calling \`${contract}.super.<method>()\` to keep the default.`
  );
}

function namesOf(missing: readonly unknown[]): string {
  const names = missing.map((name) => `\`${textOf(name)}()\``).join(', ');
  return `method${missing.length === 1 ? '' : 's'} ${names}`;
}

export const readDelegateDefaultFindings = ruleReader(
  DELEGATE_SKIPS_DEFAULT_RULE,
  ({ file, data }) => {
    const name = textOf(data['name']);
    return {
      symbol: name,
      key: `${file}:${name}`,
      message: skipMessage(
        textOf(data['contract']),
        textOf(data['delegate']),
        namesOf(listOf(data['missing'])),
      ),
    };
  },
);

export const DELEGATE_SKIPS_DEFAULT_ALLOWED = skipMessage('<Interface>', '<delegate>', 'methods');
