const Cell = () => (
  <>
    <span id="hint">Hint</span>
    <input aria-describedby="hint" id={useId()} />
  </>
);

const Dispatch = () => <><label htmlFor="d">D</label><input id="d" /></>;

export const Table = ({ rows }: { rows: { id: string; kind: string }[] }) => (
  <>
    {rows.map((row) => <Cell key={row.id} />)}
    {rows.map((row) => (row.kind === 'x' ? <Dispatch key={row.id} /> : null))}
    {Array.from(rows, (row) => <Cell key={row.id} />)}
  </>
);

export const Panel = () => {
  useEffect(() => { document.getElementById("panel")?.focus(); });
  return <div id={"panel"} />;
};

export const Panels = ({ items }: { items: string[] }) => items.flatMap((x) => [<Panel key={x} />]);
