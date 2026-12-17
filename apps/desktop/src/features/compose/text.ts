const escape = (text: string) =>
  text
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');

/** The same form that `paragraphs` in application-services/src/compose.rs produces. */
export const toParagraphs = (text: string) =>
  text
    .trim()
    .split('\n')
    .map((line) => `<p>${escape(line.trimEnd())}</p>`)
    .join('');

/** Puts another signature in the place of the old one. Text that was changed by hand stays. */
export function replaceSignature(html: string, before: string, after: string): string {
  const old = before.trim() ? toParagraphs(before) : '';
  const next = after.trim() ? toParagraphs(after) : '';
  if (old) return html.includes(old) ? html.replace(old, () => next) : html;
  return next ? `${html}<p></p>${next}` : html;
}

/** The text of the person's own editor content. Parsing this way runs and loads nothing. */
export function toText(html: string): string {
  const { body } = new DOMParser().parseFromString(html, 'text/html');
  for (const line of body.querySelectorAll('br')) line.replaceWith('\n');
  for (const block of body.querySelectorAll('p, h2, h3, li, pre')) block.append('\n');
  for (const quote of body.querySelectorAll('blockquote')) {
    const lines = quote.textContent.trimEnd().split('\n');
    quote.replaceWith(lines.map((line) => `> ${line}\n`).join(''));
  }
  return body.textContent.trimEnd();
}

const QUOTE = /(?:<p><\/p>)?<p>(?:On [^<]{5,300} wrote:|-{6,} Forwarded message -{6,})[\s\S]*$/;
const PLAIN_QUOTE = /\n*^(?:On .{5,300} wrote:|-{6,} Forwarded message -{6,})$[\s\S]*$/m;

/** What the person wrote themselves, and the signature and quote that follow it. */
export function splitOwn(text: string, signature: string, plain: boolean): [string, string] {
  const quote = text.search(plain ? PLAIN_QUOTE : QUOTE);
  const end = quote === -1 ? text.length : quote;
  const sign = plain ? signature.trim() : toParagraphs(signature);
  const signed = sign ? text.slice(0, end).lastIndexOf(sign) : -1;
  const at = signed === -1 ? end : signed;
  return [text.slice(0, at), text.slice(at)];
}
