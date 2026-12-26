import type { Api, ErrorCode } from './bindings';
import type { Transport } from './transport';

/** The one error the interface handles. `message` is written for the user. */
export class ApiError extends Error {
  readonly code: ErrorCode | 'unreachable';
  readonly details: string | null;

  constructor(code: ErrorCode | 'unreachable', message: string, details: string | null = null) {
    super(message);
    this.name = 'ApiError';
    this.code = code;
    this.details = details;
  }
}

function toApiError(error: unknown): ApiError {
  if (error instanceof ApiError) return error;
  if (error && typeof error === 'object' && 'code' in error && 'message' in error) {
    const e = error as { code: ErrorCode; message: string; details?: string | null };
    return new ApiError(e.code, e.message, e.details ?? null);
  }
  return new ApiError('unreachable', 'Could not reach the engine.', String(error));
}

export type Client = {
  call<M extends keyof Api>(method: M, params: Api[M]['params']): Promise<Api[M]['result']>;
  /** Calls `onChange` when what is on screen may be stale. Returns a stop function. */
  subscribe(onChange: () => void): () => void;
  /** The first frame is on screen. */
  shown(): void;
};

export function createClient(transport: Transport): Client {
  return {
    async call<M extends keyof Api>(method: M, params: Api[M]['params']) {
      try {
        return (await transport.send(method, params)) as Api[M]['result'];
      } catch (error) {
        throw toApiError(error);
      }
    },
    subscribe: (onChange) => transport.subscribe(onChange),
    shown: () => transport.shown?.(),
  };
}
