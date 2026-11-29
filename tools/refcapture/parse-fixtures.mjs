import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const bridge = path.join(root, '_ref/easy-uml/mermaid-bridge');
const out = path.join(root, 'docs/design/ref/parse');
const { parse } = await import(pathToFileURL(path.join(bridge, 'src/parse.mjs')));
await fs.mkdir(out, { recursive: true });
for (const [prefix, file, keyword] of [
  ['class', 'classDiagram.md', 'classDiagram'],
  ['seq', 'sequenceDiagram.md', 'sequenceDiagram'],
]) {
  const text = await fs.readFile(path.join(bridge, 'test/fixtures', file), 'utf8');
  const examples = [];
  for (const match of text.matchAll(/```mermaid(?:-example)?\n([\s\S]*?)```/g)) {
    if (match[1].includes(keyword) && !examples.includes(match[1])) examples.push(match[1]);
  }
  let failures = 0;
  for (const [i, code] of examples.entries()) {
    const name = `${prefix}-${String(i + 1).padStart(2, '0')}`;
    const result = await parse(code);
    if (!result.ok) failures++;
    await fs.writeFile(path.join(out, name + '.mmd'), code, 'utf8');
    await fs.writeFile(path.join(out, name + '.json'), JSON.stringify(result, null, 2) + '\n', 'utf8');
  }
  console.log(`${prefix}: ${examples.length} examples, ${failures} parser failures`);
}
