import { memo, useState } from 'react';
import { Row, NsRow, PairRow, PlainRow } from '../state/rows';
import DefaultRow from '../state/rows';
import { Row as ReExported } from '../state/barrel';

const LocalRow = memo(function LocalRow({ onPick }) {
  return <button onClick={onPick} />;
});
const LooseRow = memo(PlainRow, compare);

export function List({ items }) {
  const [selected, setSelected] = useState(null);
  const style = { color: 'red' };
  const pick = () => setSelected(null);
  const stable = useCallback(() => 1, []);
  return (
    <ul>
      <Row label="a" style={{ color: 'red' }} />
      <NsRow label="b" onPick={() => setSelected(1)} />
      <DefaultRow label="c" tags={['a']} />
      <LocalRow onPick={pick} />
      <LocalRow onPick={stable} />
      <PairRow label="d" style={style} />
      <PlainRow label="e" style={{}} />
      <LooseRow label="f" style={{}} />
      <ReExported label="g" style={{}} />
      <Row label="h">text child</Row>
      {items.map((item) => (
        <Row key={item.id} label={item.name} extra={{ id: item.id }} />
      ))}
    </ul>
  );
}
