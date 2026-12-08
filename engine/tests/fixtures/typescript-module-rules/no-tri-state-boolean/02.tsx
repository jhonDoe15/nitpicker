type Props = { open?: boolean };
export const Panel = ({ open }: Props) => <div>{String(open)}</div>;
export function Item(props: { selected?: boolean }) {
  return <li>{String(props.selected)}</li>;
}
