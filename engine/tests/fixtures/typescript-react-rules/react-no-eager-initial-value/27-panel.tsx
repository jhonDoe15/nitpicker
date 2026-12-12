import { useState, useRef, useMemo } from 'react';
export function Panel({ range, now }) { const derived = useMemo(() => getTimes(range, now), [range, now]); return <div />; }