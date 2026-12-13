declare const Ctx: any;
export function Caught() {
  try {
    return null;
  } catch (e) {
    var e = {};
    return <Ctx.Provider value={e} />;
  }
}
export function Field() {
  const A = class K {
    x = (<Ctx.Provider value={K} />);
  };
  return <div>{String(A)}</div>;
}
export function Members() {
  enum E {
    A = {} as any,
    B = (<Ctx.Provider value={A} />) as any,
  }
  return <div>{E.B}</div>;
}
