type PrefKey = "style" | "mode" | "lang" | "images" | "newtab";

interface Prefs {
  get(key: PrefKey): string;
  save(key: PrefKey, value: string): void;
}

interface Window { prefs: Prefs }
declare const prefs: Prefs;
