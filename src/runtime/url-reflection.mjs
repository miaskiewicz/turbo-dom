// Resolve on every read: base elements, navigation and adoption can change the
// effective URL without changing the reflected content attribute.
const URLParser = globalThis.URL;

export function documentURL(doc) {
  return doc.defaultView?.location?.href || 'about:blank';
}

function parseURL(value, base) {
  try { return new URLParser(value, base); } catch { return null; }
}

export function documentBaseURL(doc) {
  const fallback = documentURL(doc);
  const base = doc.querySelector('base[href]');
  if (!base) return fallback;
  const parsed = parseURL(base.getAttribute('href'), fallback);
  if (!parsed) return 'about:blank';
  return parsed.protocol !== 'data:' && parsed.protocol !== 'javascript:' ? parsed.href : fallback;
}

export function reflectedURL(element, attribute) {
  const raw = element.getAttribute(attribute);
  const doc = element.ownerDocument;
  if (attribute === 'action' && !raw) return documentURL(doc);
  if (raw === null) return '';
  const base = element.localName === 'base' ? documentURL(doc) : documentBaseURL(doc);
  const parsed = parseURL(raw, base);
  if (parsed) return parsed.href;
  if (attribute === 'action') return invalidAction(raw);
  return raw;
}

// Like native browser-env's invalid_form_action: Chromium retains a canonical
// serialization for invalid special URLs in form.action, unlike anchor.href.
function invalidAction(raw) {
  const match = /^(https?|ftp|wss?):\/\/([^/?#]*)(.*)$/i.exec(raw);
  if (!match) return raw.includes(':') ? raw : '';
  if (!match[2] && !match[3]) return `${match[1].toLowerCase()}:`;
  const host = match[2].replace(/%[0-9a-f]{2}|%| |[A-Z]/gi, canonicalHostCharacter);
  const suffix = match[3];
  return `${match[1].toLowerCase()}://${host}${suffix.startsWith('/') ? '' : '/'}${suffix}`;
}

function canonicalHostCharacter(character) {
  if (character === '%') return '%25';
  if (character === ' ') return '%20';
  if (character[0] !== '%') return character.toLowerCase();
  const decoded = String.fromCharCode(parseInt(character.slice(1), 16));
  return /[a-z0-9._~-]/i.test(decoded) ? decoded.toLowerCase() : character.toUpperCase();
}

function hyperlinkURL(element) {
  const raw = element.getAttribute('href');
  return raw === null ? null : parseURL(raw, documentBaseURL(element.ownerDocument));
}

export function installHyperlinkComponents(prototype) {
  Object.defineProperty(prototype, 'origin', {
    configurable: true, enumerable: true,
    get() { return hyperlinkURL(this)?.origin ?? ''; },
  });
  for (const property of ['protocol', 'username', 'password', 'host', 'hostname', 'port', 'pathname', 'search', 'hash']) {
    Object.defineProperty(prototype, property, {
      configurable: true, enumerable: true,
      get() { return hyperlinkURL(this)?.[property] ?? (property === 'protocol' ? ':' : ''); },
      set(value) {
        // Web IDL conversion can mutate/adopt this element; parse only afterward.
        const serialized = `${value}`;
        const parsed = hyperlinkURL(this);
        if (!parsed) return;
        parsed[property] = serialized;
        this.setAttribute('href', parsed.href);
      },
    });
  }
}
