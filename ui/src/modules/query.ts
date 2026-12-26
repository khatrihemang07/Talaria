/** A module's `module_query`, already bound to its id. */
export type Query = (name: string, input?: unknown) => Promise<unknown>;
