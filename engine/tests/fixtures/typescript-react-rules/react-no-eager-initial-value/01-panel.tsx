import { useState, useRef, useMemo } from 'react';
export function Panel({ range, now }) { const [times, setTimes] = useState(() => getTimes(range, now)); return <div />; }