import { describeError } from '../../shared/messages/error-chain.mts';
import { textOf } from '../../shared/values/readers.mts';
import { probeBinary } from '../tooling/native-binary/probe.mts';
import type { DoctorCheck } from './doctor-types.mts';

export type Found = Omit<DoctorCheck, 'name' | 'override'>;

export function ok(found: string): Found {
  return { status: 'ok', found };
}

export function checked(name: string, override: string | undefined, run: () => Found): DoctorCheck {
  try {
    return { name, override, ...run() };
  } catch (error) {
    return { name, override, status: 'problem', found: textOf(describeError(error)) };
  }
}

type Launch = { readonly args: readonly string[]; readonly shell: boolean };

const VERSION_LAUNCH: Launch = { args: ['--version'], shell: false };

export function whenStarts(file: string, found: Found, launch = VERSION_LAUNCH): Found {
  const probe = probeBinary(file, launch.args, launch.shell);
  return probe.usable
    ? found
    : { status: 'problem', found: `${file} cannot start: ${probe.reason}` };
}

export function startedTool(name: string, file: string, launch?: Launch): DoctorCheck {
  return checked(name, undefined, () => whenStarts(file, ok(`${file} starts`), launch));
}
