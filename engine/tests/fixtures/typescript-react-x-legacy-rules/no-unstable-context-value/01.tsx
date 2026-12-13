import { useMemo } from 'react';
declare const ThemeContext: any; declare const Store: any; declare const APP_CONTEXT: any; declare function make(): object;
export function App({ theme }: { theme: string }) {
  const value = { theme };
  const memo = useMemo(() => ({ theme }), [theme]);
  const onChange = () => {};
  return (
    <ThemeContext.Provider value={{ theme }}>
      <Store.Provider value={value}>
        <APP_CONTEXT value={onChange}>
          <ThemeContext value={[theme]}>
            <Store.Provider value={memo}>
              <Store.Provider value={make()}>
                <ThemeContext.Provider value={theme}>
                  <Store.Provider value={new Map()} />
                </ThemeContext.Provider>
              </Store.Provider>
            </Store.Provider>
          </ThemeContext>
        </APP_CONTEXT>
      </Store.Provider>
    </ThemeContext.Provider>
  );
}
export const helper = () => <Store.Provider value={{}} />;
