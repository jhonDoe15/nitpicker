import React, { forwardRef } from 'react';
export const Input = forwardRef<HTMLInputElement>((props, ref) => <input ref={ref} />);
export const Other = React.forwardRef(function Other(props, ref) { return <div ref={ref as never} />; });
export default forwardRef(() => null);
const table = { Cell: forwardRef(() => null) };
export { table };
