export interface Route { id: string; parent?: Route; children?: Route[]; deps: Route[] }
export interface Shape { kind: string; types: Shape[] }
