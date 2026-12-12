import React, { memo } from 'react';

declare function createComponent(kind: string): React.FC;
declare function makeA(): React.FC;
declare function makeB(): React.FC;
declare function withTheme(base: React.FC): React.FC;
declare function hoc(base: React.FC): React.FC;
declare const styled: { div(strings: TemplateStringsArray): React.FC };
declare class Factory {}
declare const Base: React.FC;
declare const Y: React.FC;

export function Parent({ kind }: { kind: string }) {
  const Child = () => <div />;
  const Wrapped = memo(Child);
  const Styled = styled.div``;
  const Made = createComponent(kind);
  const Cond = kind ? makeA() : makeB();
  let Later = Base;
  Later = withTheme(Base);
  function Decl() {
    return null;
  }
  const Klass = new Factory() as React.FC;
  const Alias = Made;
  return (
    <>
      <Child />
      <Wrapped />
      <Styled />
      <Made />
      <Cond />
      <Later />
      <Decl />
      <Klass />
      <Alias />
    </>
  );
}

export class Old extends React.Component {
  render() {
    const X = hoc(Y);
    return <X />;
  }
}

const Outside = hoc(Y);

export function Uses() {
  return <Outside />;
}

export function helper() {
  const W = hoc(Y);
  return <W />;
}

export function Listing({ rows }: { rows: string[] }) {
  return rows.map((row) => {
    const Row = hoc(Y);
    return <Row key={row} />;
  });
}
