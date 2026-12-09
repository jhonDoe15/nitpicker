enum Level {
  Low,
  High,
}

type Props = {
  readonly count: number;
  readonly maybe: number | undefined;
  readonly label: string;
  readonly empty: '';
  readonly title: 'title';
  readonly flag: boolean;
  readonly items: readonly string[];
  readonly level: Level;
  readonly big: bigint;
  readonly one: 1n;
  readonly zero: 0n;
  readonly unknownValue: unknown;
  readonly anything: any;
  readonly nothing: never;
  readonly onClose: (() => void) | undefined;
};

export function Panel({ count, maybe, label, empty, title, flag, items, level, big, one, zero, unknownValue, anything, nothing, onClose }: Props) {
  const total = count;
  const alias = total;
  const shown = flag && count;
  return (
    <div title={label && 'x'} hidden={count && true}>
      {count && <span />}
      {maybe && <span />}
      {label && <span />}
      {empty && <span />}
      {title && <span />}
      {flag && <span />}
      {items.length && <span />}
      {items && <span />}
      {level && <span />}
      {big && <span />}
      {one && <span />}
      {zero && <span />}
      {unknownValue && <span />}
      {anything && <span />}
      {nothing && <span />}
      {onClose && <span />}
      {!count && <span />}
      {NaN && <span />}
      {'NaN' && <span />}
      {NAN_TEXT && <span />}
      {('Na' + 'N') && <span />}
      {`N${'a'}N` && <span />}
      {String(NaN) && <span />}
      {nanLater && <span />}
      {(0 / 0 + '') && <span />}
      {flag && count && <span />}
      {flag ? count && <span /> : maybe && <span />}
      {(count as number) && <span />}
      {count! && <span />}
      {alias}
      {shown}
      {(count > 0 && <span />) || null}
    </div>
  );
}

export function Generic<T extends number | string>({ value }: { readonly value: T }) {
  return <p>{value && <span />}</p>;
}

const NAN_TEXT = 'NaN';
let nanLater = 'Na';
nanLater += 'N';
