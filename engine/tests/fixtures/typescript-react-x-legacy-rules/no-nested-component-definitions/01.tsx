import { memo, useCallback, Component, createElement } from 'react';
declare const connect: (x: unknown) => (y: unknown) => unknown; declare const List: any;
export function Outer() {
  const Inner = () => <div />;
  function Named() { return <span />; }
  const Memo = memo(() => <i />);
  const Callback = useCallback(() => <b />, []);
  const Connected = connect(null)(() => <p />);
  const helpers = { Row: () => <tr /> };
  class Nested extends Component {}
  return <List renderItem={() => <li />} Header={() => <h1 />} el={createElement('div', { Comp: () => <a /> })} />;
}
export class Page extends Component {
  renderBody() {
    const Body = () => <main />;
    return <Body />;
  }
}
export const lower = () => {
  const Fine = () => <div />;
  return Fine;
};
