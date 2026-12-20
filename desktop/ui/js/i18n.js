// Strings from macos-app/Resources/Locales/*.json (copied to assets/locales by sync-assets.sh):
// the same keys as the Mac and Android apps. English fills any key a language lacks.

export const LANGUAGES = [
  ["en", "English"], ["fa", "فارسی"], ["ar", "العربية"], ["id", "Indonesia"], ["ru", "Русский"],
  ["tr", "Türkçe"], ["uk", "Українська"], ["vi", "Tiếng Việt"], ["zh", "中文"], ["zh-Hans", "简体中文"],
];
const RTL = new Set(["fa", "ar"]);

let english = {};
let strings = {};
let current = "";

async function load(code) {
  try {
    const res = await fetch(`assets/locales/${code}.json`);
    return res.ok ? await res.json() : {};
  } catch {
    return {};
  }
}

export async function setLanguage(code) {
  code = LANGUAGES.some(([c]) => c === code) ? code : "en";
  if (code === current) return;
  if (!Object.keys(english).length) english = await load("en");
  strings = code === "en" ? english : await load(code);
  current = code;
  document.documentElement.lang = code;
  document.documentElement.dir = RTL.has(code) ? "rtl" : "ltr";
  document.querySelectorAll("[data-t]").forEach(el => { el.textContent = t(el.dataset.t); });
}

export function t(key, vars = {}) {
  let text = strings[key] ?? english[key] ?? key;
  for (const [k, v] of Object.entries(vars)) text = text.replaceAll(`{${k}}`, v);
  return text;
}

export function language() {
  return current || "en";
}
