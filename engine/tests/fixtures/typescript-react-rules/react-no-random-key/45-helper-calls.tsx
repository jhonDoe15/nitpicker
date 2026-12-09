import { genId, timeId as next, stableId, loggedId, hidden } from './ids';
import ids from './ids';
import { missing } from './missing';

export function Rows({ items }) {
  return items.map((item) => (
    <ul>
      <li key={genId()}>{item.name}</li>
      <li key={next()}>{item.name}</li>
      <li key={`${item.id}-${genId()}`}>{item.name}</li>
      <li key={stableId(item)}>{item.name}</li>
      <li key={loggedId(item)}>{item.name}</li>
      <li key={hidden()}>{item.name}</li>
      <li key={ids()}>{item.name}</li>
      <li key={missing()}>{item.name}</li>
    </ul>
  ));
}
