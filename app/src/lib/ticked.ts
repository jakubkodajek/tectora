// A checkbox that shows what is stored. `checked={value}` alone leaves the
// browser's own tick standing when the value stays as it was: after a refused
// edit, and on the next wall when it is selected before the answer (UI-001).
import { tick } from "svelte";

/** Shows `value` whenever it changes, or `key` (what the tick is about, the wall) does. */
export function stored(node: HTMLInputElement, now: { key: string; value: boolean }) {
  node.checked = now.value;
  return {
    update(next: { key: string; value: boolean }) {
      if (next.key !== now.key || next.value !== now.value) node.checked = next.value;
      now = next;
    },
  };
}

/** After `edit` was stored or refused, `node` shows the value there is `now`. */
export async function settled(node: HTMLInputElement, edit: unknown, now: () => boolean): Promise<void> {
  try {
    await edit;
  } finally {
    await tick();
    node.checked = now();
  }
}
