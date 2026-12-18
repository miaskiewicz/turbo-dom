((first, second) => {
  const descriptor = Object.getOwnPropertyDescriptor(first, 'event');
  const before = descriptor.get.call(second) === undefined;
  descriptor.set.call(second, 'borrowed');
  return [before, second.event === 'borrowed', first.event === undefined];
})(window, secondWindow)
