// A small shop and its `index.scip`, written by hand as a SCIP indexer writes it: shared by `code.ts` and `project.ts`.
import "./no-real-keychain.js";
import { writeFileSync } from "node:fs";
import { join } from "node:path";

export const shopJs = (total: string) => `function main(args) {
  return ${total}([args.length, 2]);
}
function ${total}(prices) {
  return add(prices);
}
function add(prices) {
  return prices.reduce((s, p) => s + p, 0);
}
function old() {
  return older();
}
function older() {
  return 1;
}
if (require.main === module) main(process.argv);
module.exports = { ${total}, add };
`;

const field = (n: number, body: Buffer): Buffer => {
  const size: number[] = [];
  let left = body.length;
  for (; left > 127; left >>= 7) size.push((left & 127) | 128);
  return Buffer.concat([Buffer.from([(n << 3) | 2, ...size, left]), body]);
};

type At = [name: string, line: number][];
/** `index.scip` of the shop: each definition with its extent (`scip-python` gives none), then each call. */
export function handIndex(root: string, total: string, { file = "shop.js", extents = true,
  defined = [["main", 0], [total, 3], ["add", 6], ["old", 9], ["older", 12]] as At,
  called = [[total, 1], ["add", 4], ["older", 10], ["main", 15]] as At } = {}): void {
  const occurrence = (line: number, name: string, end?: number) => field(2, Buffer.concat([
    field(1, Buffer.from([line, 4, 9])), field(2, Buffer.from(`scip-typescript npm shop 1.0.0 \`${file}\`/${name}().`)),
    ...(end === undefined ? [] : [Buffer.from([3 << 3, 1]), ...(extents ? [field(7, Buffer.from([line, 0, end, 1]))] : [])])]));
  const document = field(2, Buffer.concat([field(1, Buffer.from(file)),
    ...defined.map(([n, l]) => occurrence(l, n, l + 2)), ...called.map(([n, l]) => occurrence(l, n))]));
  writeFileSync(join(root, "index.scip"), Buffer.concat([field(1, field(2, field(1, Buffer.from("scip-typescript")))), document]));
}
