import { useState, useRef, useMemo } from 'react';
export function Panel({ range, now }) { const [times, setTimes] = useState(computeTimes(range, now)); return <div />; }