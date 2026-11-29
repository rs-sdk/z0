"use strict";

const expected = 42;
const actual = [1, 2, 3].reduce((a, b) => a + b, 36);
if (actual !== expected) {
  throw new Error(`expected ${expected}, got ${actual}`);
}
console.log("js-basic: ok");
