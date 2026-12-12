import { memo, useSyncExternalStore } from 'react';
import { useSelector } from 'react-redux';

const Row = memo(function Row({ style }) {
  return <li style={style} />;
});

export function Compiled({ id }) {
  const subscribe = (notify) => store.subscribe(id, notify);
  const value = useSyncExternalStore(subscribe, () => ({ id }));
  const picked = useSelector((state) => ({ id: state.id }));
  return <Row style={{ color: 'red' }} />;
}
