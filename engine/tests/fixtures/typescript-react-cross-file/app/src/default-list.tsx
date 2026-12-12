import Item from './default-row';

export const Entries = ({ items }: { items: string[] }) => items.map((x) => <Item key={x} />);
