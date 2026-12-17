// scip-python 0.6.6 builds `new RegExp(path.sep)`: on Windows a lone `\`, which no RegExp accepts. Loaded with
// `node --require` by `risen-learning project --index`, it escapes that one pattern and changes nothing else.
"use strict";
const Native = RegExp;
const escaped = (pattern) => (pattern === "\\" ? "\\\\" : pattern);
globalThis.RegExp = new Proxy(Native, {
  construct: (target, [pattern, flags], newTarget) => Reflect.construct(target, [escaped(pattern), flags], newTarget),
  apply: (target, self, [pattern, flags]) => Reflect.apply(target, self, [escaped(pattern), flags]),
});
