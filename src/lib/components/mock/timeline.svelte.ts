// Drives the drawn system screens: a list of named scenes, each held for a
// number of milliseconds, played in a loop for as long as the component lives.

export type Scenes<T extends string> = readonly (readonly [T, number])[];

/** Whether the user asked the system for less motion. */
export const reducedMotion =
  typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

/** A transition length, or 0 when the user asked for less motion. */
export const ms = (duration: number) => (reducedMotion ? 0 : duration);

/** Must be called while a component initialises. `scenes` is re-read when its inputs change. */
export function timeline<T extends string>(scenes: () => Scenes<T>) {
  let index = $state(0);

  $effect(() => {
    const list = scenes();
    let i = 0;
    let timer: ReturnType<typeof setTimeout>;
    index = 0;
    const next = () => {
      timer = setTimeout(() => {
        i = (i + 1) % list.length;
        index = i;
        next();
      }, list[i][1]);
    };
    next();
    return () => clearTimeout(timer);
  });

  return {
    /** The current scene. */
    get at(): T {
      return scenes()[index][0];
    },
    /** Whether the loop is at or past `name` in this cycle. */
    reached(name: T): boolean {
      const i = scenes().findIndex(([n]) => n === name);
      return i >= 0 && index >= i;
    },
  };
}
