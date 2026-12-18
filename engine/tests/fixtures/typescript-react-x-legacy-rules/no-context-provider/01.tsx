declare const ThemeContext: any; declare const Store: any; declare const app: any;
export const A = () => <ThemeContext.Provider value={1}><i /></ThemeContext.Provider>;
export const B = () => <Store.Provider value={1} />;
export const C = () => <app.UserContext.Provider value={1} />;
export const D = () => <ThemeContext value={1} />;
export const E = () => <Provider value={1} />;
declare const Provider: any;
