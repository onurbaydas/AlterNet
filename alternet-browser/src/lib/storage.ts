/** localStorage that never throws: storage can be disabled or full. */
export function readStored(key: string): string | null {
  try {
    return localStorage.getItem(`alternet.${key}`);
  } catch {
    return null;
  }
}

export function writeStored(key: string, value: string) {
  try {
    localStorage.setItem(`alternet.${key}`, value);
  } catch {
    /* the setting then lasts until the window closes */
  }
}
