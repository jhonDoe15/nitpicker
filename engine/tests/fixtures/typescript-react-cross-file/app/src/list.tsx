import { Row } from './row';

export const List = ({ items }: { items: { id: string }[] }) => (
  <ul>{items.map((item) => <Row key={item.id} item={item} />)}</ul>
);
