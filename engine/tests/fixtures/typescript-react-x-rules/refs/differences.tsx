import { forwardRef, useRef } from 'react';
import { configApiRef } from './apis';

const errorApiRef = createApiRef({ id: 'core.error' });

function wrapWithRef(ref: React.RefObject<HTMLElement>, callback: () => void) {
  return () => {
    if (ref.current) {
      callback();
    }
  };
}

function measure(ref: React.RefObject<HTMLElement>) {
  return ref.current?.offsetWidth ?? 0;
}

export function Page() {
  const apis = useApiHolder();
  const errorApi = apis.get(errorApiRef);
  const configApi = apis.get(configApiRef);
  const nodeRef = useRef<HTMLElement>(null);
  const onEnter = wrapWithRef(nodeRef, () => undefined);
  const width = measure(nodeRef);
  return <Transition onEnter={onEnter} nodeRef={nodeRef} width={width} api={errorApi} config={configApi} />;
}

export const Field = forwardRef<HTMLInputElement, { name: string }>((props, ref) => {
  const size = measure(ref);
  return <input ref={ref} name={props.name} size={size} />;
});

export function Typed({ inputRef }: { inputRef: React.RefObject<HTMLInputElement> }) {
  return <input value={read(inputRef)} />;
}
