(() => {
  const host = document.createElement('section');
  host.id = 'selector-receivers-host';
  const element = document.createElement('span');
  element.className = 'selector-receivers-target';
  host.append(element);
  const shadowHost = document.createElement('div');
  const shadow = shadowHost.attachShadow({ mode: 'open' });
  const shadowElement = document.createElement('span');
  shadowElement.className = 'selector-receivers-target';
  shadow.append(shadowElement);
  host.append(shadowHost);
  document.body.append(host);
  const fragment = document.createDocumentFragment();
  const fragmentElement = document.createElement('span');
  fragmentElement.className = 'selector-receivers-target';
  fragment.append(fragmentElement);
  const symbol = Symbol('selector');
  const capture = (call) => {
    try {
      return { kind: 'return', value: call() };
    } catch (error) {
      const message = error?.message == null ? null : String(error.message);
      return {
        kind: 'throw',
        name: error?.name ?? null,
        messageUtf16: message == null ? null : Array.from(
          { length: message.length }, (_, index) => message.charCodeAt(index),
        ),
      };
    }
  };
  try {
    return {
      symbol: {
        fragmentQuery: capture(() => fragment.querySelector(symbol)),
        fragmentQueryAll: capture(() => fragment.querySelectorAll(symbol)),
        shadowQuery: capture(() => shadow.querySelector(symbol)),
        shadowQueryAll: capture(() => shadow.querySelectorAll(symbol)),
        webkitMatches: capture(() => element.webkitMatchesSelector(symbol)),
        elementMatchesControl: capture(() => element.matches(symbol)),
        documentQueryControl: capture(() => document.querySelector(symbol)),
        documentQueryAllControl: capture(() => document.querySelectorAll(symbol)),
      },
      compatibleBorrowed: {
        elementMatches: capture(() => Element.prototype.matches.call(element, '.selector-receivers-target')),
        webkitMatches: capture(() => Element.prototype.webkitMatchesSelector.call(element, '.selector-receivers-target')),
        fragmentQuery: capture(() => DocumentFragment.prototype.querySelector.call(fragment, '.selector-receivers-target') === fragmentElement),
        shadowAsFragment: capture(() => DocumentFragment.prototype.querySelector.call(shadow, '.selector-receivers-target') === shadowElement),
        documentQuery: capture(() => Document.prototype.querySelector.call(document, '#selector-receivers-host') === host),
      },
      incompatibleBorrowed: {
        elementOnDocument: capture(() => Element.prototype.matches.call(document, '.selector-receivers-target')),
        elementOnFragment: capture(() => Element.prototype.matches.call(fragment, '.selector-receivers-target')),
        elementOnShadow: capture(() => Element.prototype.matches.call(shadow, '.selector-receivers-target')),
        elementOnPlain: capture(() => Element.prototype.matches.call({}, '.selector-receivers-target')),
        elementOnNull: capture(() => Element.prototype.matches.call(null, '.selector-receivers-target')),
        webkitOnDocument: capture(() => Element.prototype.webkitMatchesSelector.call(document, '.selector-receivers-target')),
        webkitOnPlain: capture(() => Element.prototype.webkitMatchesSelector.call({}, '.selector-receivers-target')),
        fragmentOnDocument: capture(() => DocumentFragment.prototype.querySelector.call(document, '.selector-receivers-target')),
        documentOnFragment: capture(() => Document.prototype.querySelector.call(fragment, '.selector-receivers-target')),
        elementQueryOnShadow: capture(() => Element.prototype.querySelector.call(shadow, '.selector-receivers-target')),
      },
      receiverBeforeConversion: {
        elementPlainSymbol: capture(() => Element.prototype.matches.call({}, symbol)),
        webkitPlainSymbol: capture(() => Element.prototype.webkitMatchesSelector.call({}, symbol)),
        fragmentDocumentSymbol: capture(() => DocumentFragment.prototype.querySelector.call(document, symbol)),
        documentFragmentSymbol: capture(() => Document.prototype.querySelector.call(fragment, symbol)),
      },
    };
  } finally {
    host.remove();
  }
})()
