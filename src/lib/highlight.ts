import hljs from 'highlight.js/lib/core';
import javascript from 'highlight.js/lib/languages/javascript';
import typescript from 'highlight.js/lib/languages/typescript';
import python from 'highlight.js/lib/languages/python';
import rust from 'highlight.js/lib/languages/rust';
import css from 'highlight.js/lib/languages/css';
import json from 'highlight.js/lib/languages/json';
import bash from 'highlight.js/lib/languages/bash';
import sql from 'highlight.js/lib/languages/sql';
import xml from 'highlight.js/lib/languages/xml';
import cpp from 'highlight.js/lib/languages/cpp';
import csharp from 'highlight.js/lib/languages/csharp';
import go from 'highlight.js/lib/languages/go';
for (const [name, definition] of Object.entries({
  javascript,
  typescript,
  python,
  rust,
  css,
  json,
  bash,
  sql,
  xml,
  cpp,
  csharp,
  go,
}))
  hljs.registerLanguage(name, definition);
export function highlight(text: string) {
  return hljs.highlightAuto(text).value;
}
