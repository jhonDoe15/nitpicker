import { AllFilter } from "./filters";
declare const app: { useGlobalFilters(...filters: unknown[]): void };
app.useGlobalFilters(new AllFilter());
