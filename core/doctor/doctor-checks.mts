import { describeError } from '../../shared/messages/error-chain.mts';
import { textOf } from '../../shared/values/readers.mts';
import { probeBinary } from '../tooling/native-binary/probe.mts';
import type { DoctorCheck } from './doctor-types.mts';

type Found = Omit<DoctorCheck, 'name' | 'override'>;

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

export function startedTool(
  name: string,
  file: string,
  args: readonly string[] = ['--version'],
  options: { readonly shell?: boolean } = {},
): DoctorCheck {
  return checked(name, undefined, () => {
    const probe = probeBinary(file, args, options);
    return probe.usable
      ? ok(`${file} starts`)
      : { status: 'problem', found: `${file} cannot start: ${probe.reason}` };
  });
}
