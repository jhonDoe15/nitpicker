import { useMemo } from 'react';
const EMPTY: string[] = [];
export function List({ items = [], style = {}, onClick = () => {}, label = 'x', rows = EMPTY, re = /x/u, made = new Set() }: any) {
  return <ul style={style} onClick={onClick}>{label}{items}{rows}{String(re)}{made.size}</ul>;
}
export function Props(props: any) {
  const { size = {}, list = useMemo(() => [], []) } = props;
  return <div>{size}{list}</div>;
}
export const Arrow = ({ value = Object.create(null) }: any) => <i>{value}</i>;
export function helper({ value = {} }: any) {
  return value;
}
