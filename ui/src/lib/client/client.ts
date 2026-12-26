import type { Api, ErrorCode } from './bindings';
import type { DeviceInfo, PairControls, Saved, Transport } from './transport';

/** The one error the interface handles. `message` is written for the user. */
export class ApiError extends Error {
  readonly code: ErrorCode;
  readonly details: string | null;

  constructor(code: ErrorCode, message: string, details: string | null = null) {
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
  /** The device the interface runs on. */
  device(): Promise<DeviceInfo>;
  /** What was last seen of a read, where this device keeps a saved copy. */
  saved<M extends keyof Api>(
    method: M,
    params: Api[M]['params'],
  ): Promise<{ value: Api[M]['result']; at: number } | null>;
  pair: PairControls | null;
  /** A change's answer was lost and is being asked for again. Returns a stop function. */
  onChecking(listener: () => void): () => void;
  /** The engine has stopped saying anything. Returns a stop function. */
  onSilence(listener: () => void): () => void;
  /** Why pairing from the address bar failed, told once. */
  pairError(): string | null;
};

export function createClient(transport: Transport): Client {
  const guarded = async <T>(run: () => Promise<T>): Promise<T> => {
    try {
      return await run();
    } catch (error) {
      throw toApiError(error);
    }
  };
  const { pair } = transport;
  return {
    call<M extends keyof Api>(method: M, params: Api[M]['params']) {
      return guarded(() => transport.send(method, params) as Promise<Api[M]['result']>);
    },
    subscribe: (onChange) => transport.subscribe(onChange),
    shown: () => transport.shown?.(),
    device: () => guarded(() => transport.device()),
    async saved<M extends keyof Api>(method: M, params: Api[M]['params']) {
      // A saved copy that cannot be read is no saved copy.
      const found = await transport.saved?.(method, params).catch(() => null);
      return (found ?? null) as Saved<Api[M]['result']> | null;
    },
    pair: pair
      ? {
          scan: () => guarded(() => pair.scan()),
          code: (address, code) => guarded(() => pair.code(address, code)),
          leave: () => guarded(() => pair.leave()),
        }
      : null,
    onChecking: (listener) => transport.onChecking?.(listener) ?? (() => {}),
    onSilence: (listener) => transport.onSilence?.(listener) ?? (() => {}),
    pairError: () => transport.pairError?.() ?? null,
  };
}
