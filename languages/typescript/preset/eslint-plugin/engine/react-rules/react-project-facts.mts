import { packageDependsOn } from '../../rules/react/support/package-facts.mts';
import {
  hydratesServerMarkup,
  loadedWithoutSsr,
} from '../../rules/react/hydration/reach/client-only-files.mts';

export const UNESCAPED_SETTING = /escapeValue\s*:\s*false/u;

export const centralHandler =
  /new\s+MutationCache\s*\(\s*\{[^]{0,400}?\bonError\b|\bmutations\s*:\s*\{[^}]{0,400}?\bonError\b/u;

export const SERVER_COMPONENT_PACKAGES = [
  'next',
  'waku',
  'rwsdk',
  'vinext',
  'gatsby',
  'expo-router',
  '@react-router/dev',
  '@tanstack/react-start',
  '@lazarv/react-server',
  '@vitejs/plugin-rsc',
  '@parcel/rsc',
  'react-server-dom-webpack',
  'react-server-dom-turbopack',
  'react-server-dom-parcel',
  'react-server-dom-esm',
];
export const CLIENT_DIRECTIVE = /^\s*(?:'use client'|"use client")/mu;

const SERVER_RENDERERS = [
  'next',
  '@remix-run/react',
  'gatsby',
  'vike',
  'vike-react',
  '@astrojs/react',
  'waku',
  '@tanstack/react-start',
];

export function serverRendered(filename: string): boolean {
  return (
    (packageDependsOn(filename, SERVER_RENDERERS) ||
      (packageDependsOn(filename, ['react-dom']) && hydratesServerMarkup(filename))) &&
    !loadedWithoutSsr(filename)
  );
}
