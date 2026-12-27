// Every language is there before the tests: they change language between two lines, where the
// interface waits for the texts of one (`main.ts`).
import { LANGUAGES, loadLanguage } from "./index";

await Promise.all(LANGUAGES.map((l) => loadLanguage(l.id)));
