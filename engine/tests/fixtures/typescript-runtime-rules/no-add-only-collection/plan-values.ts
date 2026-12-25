export const Plan = { Free: 'free', Pro: 'pro' } as const;
export type Plan = (typeof Plan)[keyof typeof Plan];
export type AnyPlan = Plan;
