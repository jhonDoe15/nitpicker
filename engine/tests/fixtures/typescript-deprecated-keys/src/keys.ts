import { optional } from './old';

enum Kind {
  Member = 'member',
  Enum = 'enum',
}

type EnumMember = {
  type: 'enum';
  /** @deprecated always false */
  computed: boolean;
};
type Member = { type: 'member'; computed: boolean };
type Method = {
  type: 'method';
  /** @deprecated never set */
  computed: boolean;
};
type Bare = { type: 'bare' };
interface Base {
  /** @deprecated of every child */
  computed: boolean;
}
interface Child<T> extends Base {
  type: T;
  computed: boolean;
}
type Other = { type: string; computed: boolean };
type ByEnum =
  | {
      kind: Kind.Enum;
      /** @deprecated always false */
      computed: boolean;
    }
  | { kind: Kind.Member; computed: boolean };
type Result =
  | {
      ok: true;
      value: number;
      /** @deprecated always empty */
      reason: string;
    }
  | { ok: false; reason: string };
type Numbered =
  | {
      version: 1;
      /** @deprecated split into two */
      name: string;
    }
  | { version: 2; name: string };
type Optional =
  | {
      type: 'a';
      /** @deprecated always true */
      optional: boolean;
    }
  | { type: 'b'; optional: boolean };
type Untagged =
  | {
      left: number;
      /** @deprecated count instead */
      size: number;
    }
  | { right: number; size: number };

declare function use(node: Member | EnumMember | undefined): void;
declare function useThree(node: Member | EnumMember | Method): void;
declare function useCall(node: { type: 'member' | 'call'; computed: boolean } | EnumMember): void;
declare function useBare(node: Bare | Member | EnumMember): void;
declare function useChild(node: Child<'child'> | EnumMember): void;
class Built implements Base {
  type = 'built' as const;
  computed = true;
}
interface Left extends Child<'left'> {}
interface Right extends Child<'left'> {}
interface Diamond extends Left, Right {}
declare function useAbove(
  node: Pick<Child<'child'>, 'type' | 'computed'> | Built | Diamond | Member | EnumMember,
): void;
declare function useOther(node: Other | EnumMember): void;
declare function useEither(node: Method | EnumMember): void;
declare function useUntagged(node: Untagged): void;
declare function useOptional(node: Optional): void;
declare const type: 'member';
declare const either: 'member' | 'enum';
declare const perhaps: { type?: 'enum' };
declare const anything: any;
declare const size: { size: number };
declare const twoOthers: 'enum' | 'method';
declare const memberOrCall: 'member' | 'call';
declare const rest: { type: 'member' };
declare const computed: boolean;

use({ type: 'member', computed: true }); // narrowed: computed
use({ type: 'enum', computed: true });
// prettier-ignore
use({ 'type': 'member', 'computed': true }); // narrowed: 'computed'
use({ type: 'member' as const, computed: true }); // narrowed: computed
use({ type: `member`, computed }); // narrowed: computed
use({ type, computed: true }); // narrowed: computed
use({ type: type, computed: true }); // narrowed: computed
use({ type: either, computed: true });
use({ computed: true, ...rest });
use({ type: 'member', computed: true, ...size }); // narrowed: computed
use({ type: 'member', computed: true, ...perhaps });
use({ ...perhaps, type: 'member', computed: true }); // narrowed: computed
use({ type: 'member', computed: true, ...(computed && { type: 'enum' as const }) });
use({ type: 'member', computed: true, ...anything });
useThree({ type: either, computed: true });
useThree({ type: twoOthers, computed: true });
useCall({ type: memberOrCall, computed: true }); // narrowed: computed
export function spread<T extends object>(more: T) {
  use({ type: 'member', computed: true, ...more });
}
useThree({ type: 'member', computed: true }); // narrowed: computed
useThree({ type: 'method', computed: true });
useBare({ type: 'member', computed: true }); // narrowed: computed
useBare({ type: 'enum', computed: true });
useChild({ type: 'child', computed: true });
useAbove({ type: 'child', computed: true });
useAbove({ type: 'built', computed: true });
useAbove({ type: 'left', computed: true });
useAbove({ type: 'member', computed: true }); // narrowed: computed
useOther({ type: 'member', computed: true }); // narrowed: computed
useOther({ type: 'enum', computed: true });
useEither({ type: 'enum', computed: true });
useUntagged({ right: 1, size: 2 });
useOptional({ type: 'b', optional });
useOptional({ type: 'b', optional: true }); // narrowed: optional

export const members: ByEnum[] = [
  { kind: Kind.Member, computed: true }, // narrowed: computed
  { kind: Kind.Enum, computed: true },
];
export const failed: Result = { ok: false, reason: 'late' }; // narrowed: reason
export const passed: Result = { ok: true, value: 1, reason: '' };
export const second: Numbered = { version: 2, name: 'b' }; // narrowed: name
export const first: Numbered = { version: 1, name: 'a' };
export const nested = {
  inner: { type: 'member', computed: true }, // narrowed: computed
} satisfies { inner: Member | EnumMember };
export const alone: EnumMember = { type: 'enum', computed: false };
