import React, { createRef, Component } from 'react';
export function Field() {
  const ref = createRef<HTMLInputElement>();
  return <input ref={ref} />;
}
export function useInput() {
  return React.createRef();
}
export class Old extends Component {
  ref = createRef();
}
const moduleRef = createRef();
export function helper() {
  return createRef();
}
export const Arrow = () => {
  const handler = () => createRef();
  return <button onClick={handler} type="button" />;
};
export { moduleRef };
