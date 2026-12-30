type PrefKey = "style" | "mode" | "lang" | "images" | "newtab";

interface Prefs {
  get(key: PrefKey): string;
  save(key: PrefKey, value: string): void;
}

interface Window { prefs: Prefs }
declare const prefs: Prefs;

/** O tradutor que vem no Chrome e no Edge. O TypeScript ainda não o conhece. */
interface Translator { translate(text: string): Promise<string> }
interface TranslationPair { sourceLanguage: string; targetLanguage: string }
declare const Translator: {
  availability(pair: TranslationPair): Promise<"available" | "downloadable" | "downloading" | "unavailable" | null>;
  create(options: TranslationPair & { monitor?(monitor: EventTarget): void }): Promise<Translator>;
};
