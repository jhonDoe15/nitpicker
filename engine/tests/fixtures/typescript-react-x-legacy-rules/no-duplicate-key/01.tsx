declare const items: string[];
export const A = () => (
  <ul>
    <li key="a" />
    <li key="a" />
    <li key="b" />
  </ul>
);
export const B = () => <>{[<i key="x" />, <b key="y" />, <s key="x" />]}</>;
export const C = () => <ul>{items.map((item) => <li key="static">{item}</li>)}</ul>;
export const D = () => <ul>{items.map((item) => <li key={item}>{item}</li>)}</ul>;
export const E = () => (
  <ul>
    <li key="a" />
    <li key="a" />
    <li key="c" />
  </ul>
);
export const F = () => <div>{items.map(function (item) { return <p key="same" />; })}</div>;
