# Cross-document MutationObserver order

The local control uses three retained documents and one observer. Its callback mutates a second document. Chrome 158.0.8127.88 delivers the first four records in mutation order, then the callback's record in a second delivery.

- Chrome executable SHA-256: `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`
- Collector SHA-256: `1bfbac684d9e5a19752067cab7d2090822fc91b78d340c44e192ebbb9e9149a4`
- Result SHA-256: `571075ebdf05234121f64ef78777e457a22a3e2f60b935ca9326a60a1ec2261d`

This checks ordinary DOM calls and callback reentry. It does not check native queued events or termination recovery.
