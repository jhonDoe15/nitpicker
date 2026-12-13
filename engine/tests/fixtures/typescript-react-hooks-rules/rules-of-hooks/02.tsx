import { useEffect, useEffectEvent, use } from 'react';

export function Chat({ room, cb }: { room: string; cb: (fn: () => void) => void }) {
  const onConnected = useEffectEvent(() => {
    console.log(room);
  });
  useEffect(() => {
    onConnected();
  }, []);
  cb(onConnected);
  const call = onConnected;
  useEffectEvent(() => {});
  const value = room ? use(Promise.resolve(room)) : null;
  // $FlowFixMe[react-rule-hook]
  if (value) useEffect(() => {});
  return call;
}

export function useStream() {
  while (true) {
    if (Math.random()) break;
  }
  const label = `x` ?? useLabel();
  return label;
}

function useLabel() {
  return 'x';
}
