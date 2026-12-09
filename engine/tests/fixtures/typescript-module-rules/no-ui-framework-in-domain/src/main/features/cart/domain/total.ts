import { format } from '../../../shared/format';
import { read } from '@/main/shared/plain';
import { store } from '@/main/shared/store';
import { element } from '../../../../lib/helper';
import type { ReactNode } from 'react';
export * from 'react-dom/client';
import styled = require('styled-components');
const lazy = import('@mui/material');
export function total(items: number[]) { return format(items.length) + read('x') + String(store) + String(element) + String(lazy) + String(styled); }
