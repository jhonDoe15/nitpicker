import { omitted } from '../../../../../../shared/config.mts';
import { fieldsOf } from '../../../../../../shared/values/readers.mts';
import type { Override, Partition, PlanGroup } from '../oxlint-shapes.mts';

type Member = { readonly group: PlanGroup; readonly override: Override };

const OWN_RUN_FILES = 1000;
const OWN_SETTING = 'nitpicker';

function settingsFor(settings: unknown, loadsPlugins: boolean): unknown {
  const given = fieldsOf(settings ?? {});
  const own = Object.keys(given).filter((name) => name.startsWith(OWN_SETTING));
  return loadsPlugins ? given : omitted(given, own);
}

function ownRun({ files }: PlanGroup): string | undefined {
  return files.length < OWN_RUN_FILES ? undefined : files[0];
}

/**
 * The groups that share an oxlint run: those with the same settings, apart from those that load plugins. oxlint copies
 * the settings for every file, so a run without plugins goes without the ones only our own plugins read. It also tries
 * every file on every pattern of the run, so a large group runs on its own, where one pattern fits all.
 */
export function settingsPartitions(
  members: readonly Member[],
  isBridged: (rule: string) => boolean,
): Partition[] {
  const placed = members.map((member) => {
    const loadsPlugins = Object.keys(member.override.rules).some(isBridged);
    const settings = settingsFor(member.group.settings, loadsPlugins);
    const key = JSON.stringify([settings, loadsPlugins, ownRun(member.group)]);
    return { ...member, settings, key };
  });
  return [...Map.groupBy(placed, ({ key }) => key).values()].map((sharing) => ({
    settings: sharing[0]?.settings ?? {},
    files: sharing.flatMap(({ group }) => group.files),
    overrides: sharing.map(({ override }) => override),
  }));
}
