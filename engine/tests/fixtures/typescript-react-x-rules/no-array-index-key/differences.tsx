export function Skeleton({ items }: { items: { id: string }[] }) {
  const spread = [...Array(5)].map((_, index) => <span key={index} />);
  const filled = Array(3).fill(null).map((_, index) => <i key={index} />);
  const made = new Array(2).fill(0).map((_, index) => <b key={index} />);
  const sized = Array.from({ length: 4 }).map((_, index) => <s key={index} />);
  const blank = Array(4).fill(null);
  const spacers = blank.map((_, index) => <u key={index} />);
  const rows = items.map((item, index) => <em key={index}>{item.id}</em>);
  const listed = Array.from(items).map((item, index) => <q key={index}>{item.id}</q>);
  return <div>{spread}{filled}{made}{sized}{spacers}{rows}{listed}</div>;
}
