import React from 'react';
type Row = [string, JSX.Element];
type Rows = Row[];
interface Holder { rows: [string, React.ReactNode][]; pair: [number, JSX.Element] }
declare const items: string[];
export const tabs = [['Home', <Home />], ['About', <About />]];
export const one: Row = ['x', <Home />];
export const many: Rows = [['x', <Home />]];
export const held: Holder = { rows: [['x', <Home />]], pair: [1, <About />] };
export const asserted = [['x', <Home />]] as const;
export const satisfied = ['x', <Home />] satisfies Row;
export const mapped = items.map((item) => [item, <Home />]);
export const typedMap = items.map((item): Row => [item, <Home />]);
const list: Rows = [];
list.push(['x', <Home />]);
export const out: Row[] = [];
out.unshift(['y', <About />]);
export const inJsx = <ul>{[<Home />, 'label']}</ul>;
export const triple = [['a', <Home />, 'b']];
export const nullLabel = [[null, <Home />]];
export const undefinedLabel = [[undefined, <Home />]];
export const branches = [['x', items.length ? <Home /> : <About />]];
export const readonlyRows: ReadonlyArray<readonly [string, JSX.Element]> = [['x', <Home />]];
export function Rows2({ rows = [['x', <Home />]] }: { rows?: Row[] }) { return rows; }
declare const Home: () => JSX.Element; declare const About: () => JSX.Element;
