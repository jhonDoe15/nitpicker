export function Panel() {
  return <div>{typeof window !== 'undefined' ? <Wide /> : <Narrow />}</div>;
}

function Wide() {
  return <section />;
}

function Narrow() {
  return <aside />;
}
