const SHARED = {};
export function useHidden() {
  return SHARED;
}
export function useShadowed(flag: boolean) {
  if (flag) {
    const SHARED = {};
    return SHARED;
  }
  return SHARED;
}
export function useGiven(make: () => object) {
  return make();
}
function make() {
  return {};
}
export const keepMake = make;
