import { runGit } from '../../diff/git/repository/command.mts';
import { newReportFolders } from '../../diff/git/repository/git.mts';
import { byText } from '../../../shared/text-order/by-text.mts';

function lines(output: string): string[] {
  return output.split('\0').filter(Boolean);
}

export function changedFiles({
  repositoryRoot,
  mergeBaseSha,
}: {
  readonly repositoryRoot: string;
  readonly mergeBaseSha: string;
}): string[] {
  const tracked = runGit(repositoryRoot, [
    'diff',
    '--name-only',
    '--no-renames',
    '-z',
    mergeBaseSha,
  ]);
  const untracked = runGit(repositoryRoot, ['ls-files', '-z', '--others', '--exclude-standard']);
  const reports = newReportFolders(repositoryRoot).map((folder) => `${folder}/`);
  const added = lines(untracked).filter(
    (file) => !reports.some((folder) => file.startsWith(folder)),
  );
  return [...new Set([...lines(tracked), ...added])].toSorted(byText);
}
