/** The shell's events: inside this window, and through the page to its others. */
type Listener = (event: { payload: never }) => void;

const listeners = new Map<string, Set<Listener>>();
let toOthers: (name: string, payload: unknown) => void = () => {};

export async function listen(name: string, heard: Listener): Promise<() => void> {
  const all = listeners.get(name) ?? new Set();
  listeners.set(name, all.add(heard));
  return () => void all.delete(heard);
}

/** In this window alone. */
export async function emitHere(name: string, payload?: unknown): Promise<void> {
  for (const heard of listeners.get(name) ?? []) heard({ payload: payload as never });
}

export async function emit(name: string, payload?: unknown): Promise<void> {
  toOthers(name, payload);
  return emitHere(name, payload);
}

/** There is one window of each kind here, and each takes only what is its. */
export const emitTo = (_window: string, name: string, payload?: unknown) => emit(name, payload);

export function passOn(send: typeof toOthers) {
  toOthers = send;
}

export const once = listen;
