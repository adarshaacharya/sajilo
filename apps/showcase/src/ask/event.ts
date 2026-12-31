/** The shell's events, inside this one window. */
type Listener = (event: { payload: never }) => void;

const listeners = new Map<string, Set<Listener>>();

export async function listen(name: string, heard: Listener): Promise<() => void> {
  const all = listeners.get(name) ?? new Set();
  listeners.set(name, all.add(heard));
  return () => void all.delete(heard);
}

export async function emit(name: string, payload?: unknown): Promise<void> {
  for (const heard of listeners.get(name) ?? []) heard({ payload: payload as never });
}

export const once = listen;
