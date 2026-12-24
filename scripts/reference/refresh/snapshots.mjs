import { writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const RUFF_OPTION = /^--refresh-ruff(?:=(.+))?$/u;

async function refreshRuff(ruff, { stderr, reference, root }) {
  const { installedRuffRules, isOlderVersion, withSelectedNewerRules } = reference;
  const { formattedText, readRuffSnapshot, RUFF_RULES_FILE } = reference;
  const snapshot = installedRuffRules(ruff);
  if (snapshot === undefined) {
    throw new Error(`ruff could not be run as ${ruff}: pass its path as --refresh-ruff=<path>`);
  }
  const previous = readRuffSnapshot();
  const committed = previous.version;
  if (committed !== undefined && isOlderVersion(snapshot.version, committed)) {
    stderr.write(
      `Warning: ruff ${snapshot.version} is older than ruff ${committed}, which the committed snapshot comes from; the rules it lacks drop out of the reference.\n`,
    );
  }
  const file = path.relative(root, fileURLToPath(RUFF_RULES_FILE));
  await writeFile(
    RUFF_RULES_FILE,
    await formattedText(root, file, JSON.stringify(withSelectedNewerRules(snapshot, previous))),
  );
}

async function refreshJvm({ reference, root }) {
  const { formattedText, liveToolText, TOOL_TEXT_TOOLS, toolTextFile } = reference;
  for (const tool of TOOL_TEXT_TOOLS) {
    const file = toolTextFile(tool);
    const snapshot = path.relative(root, fileURLToPath(file));
    await writeFile(file, await formattedText(root, snapshot, JSON.stringify(liveToolText(tool))));
  }
}

export async function refreshSnapshots(options, context) {
  const ruffOption = options.map((option) => RUFF_OPTION.exec(option)).find(Boolean);
  if (ruffOption !== undefined) {
    await refreshRuff(ruffOption[1] ?? 'ruff', context);
  }
  if (options.includes('--refresh-jvm')) {
    await refreshJvm(context);
  }
}
