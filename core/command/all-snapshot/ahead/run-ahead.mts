import type { NitpickerConfig } from '../../../../shared/values/config-types.mts';
import { outputRootFor } from '../../../diff/reporting/reporters.mts';
import { engineTrace } from '../../../../shared/engine/engine-rows.mts';
import { diskReason } from '../../../diff/git/head-checkout/memory/disk-reason.mts';
import type { ConfiguredCli } from '../../comparison/run-context.mts';
import { type CheckoutAhead, startCheckoutAhead } from './checkout-ahead.mts';

export type AheadCli = ConfiguredCli & { readonly ahead: CheckoutAhead | undefined };

function checkoutAhead(
  { options, environment, sharedHeadWorktree, stderr }: ConfiguredCli,
  currentProjectRoot: string,
  { preset }: NitpickerConfig,
): CheckoutAhead | undefined {
  const capturesWorkingTree = options.all && !options.fix && !options.staged;
  return capturesWorkingTree && sharedHeadWorktree === undefined && preset !== 'java'
    ? startCheckoutAhead({
        projectRoot: currentProjectRoot,
        outputRoot: outputRootFor(currentProjectRoot, options.outputRoot, 'snapshot'),
        environment,
        onDisk: diskReason(options, environment, preset),
        trace: engineTrace(environment, (line) => stderr.write(`nitpicker: ${line}\n`)),
      })
    : undefined;
}

export async function withCheckoutAhead(
  cli: ConfiguredCli,
  project: { readonly currentProjectRoot: string; readonly config: NitpickerConfig },
  run: (cli: AheadCli) => Promise<number>,
): Promise<number> {
  const ahead = checkoutAhead(cli, project.currentProjectRoot, project.config);
  try {
    return await run({ ...cli, ahead });
  } finally {
    await ahead?.cancel();
  }
}
