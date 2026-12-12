import { memo } from 'react';
import * as React from 'react';

function RowBase({ label }) {
  return <li>{label}</li>;
}

export const Row = memo(RowBase);
export const NsRow = React.memo(RowBase);
export const PairRow = memo(RowBase, (a, b) => a.label === b.label);
export const PlainRow = RowBase;
export default memo(RowBase);
