# SVG anchor relList

Chrome 158.0.8127.88 exposes a branded, stable DOMTokenList on `SVGAElement.prototype`. The control checks the descriptor, reflection, supported tokens and receiver brands.

- Chrome executable SHA-256: `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`
- Collector SHA-256: `162bab1b813f47956f37403782bc81740e76804be44590b7200d4b691bcee1e3`
- Result SHA-256: `bba9830ada44d0a63f45d96b29a597ae04d62d7a5bf68e37b406cfb014a9a0a9`

A second control checks foreign-realm getters, clone and adoption identity, poisoned prototypes and receiver branding.

- Realms collector SHA-256: `99cb526200c6a2c116761195fda9c63719e216a507d26d98091d539576287685`
- Realms result SHA-256: `f8f97ca73ebc36b75ccea4922894d04fd35e649ce694a82d56175f8c5e6f86ee`
