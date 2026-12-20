import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';

const read = path => readFileSync(new URL('../' + path, import.meta.url), 'utf8');
const html = read('docs/index.html');
const data = html.match(/<script type="application\/json" id="samples">([\s\S]*?)<\/script>/)[1];
const script = html.match(/<script>([\s\S]*?)<\/script>/)[1];
const samples = JSON.parse(data);

// A small event harness for the same script visitors run. No DOM packages needed.
function open() {
  class Element {
    children = [];
    events = {};
    dataset = {};
    textContent = '';
    append(...nodes) { this.children.push(...nodes); }
    replaceChildren(...nodes) { this.children = nodes; }
    setAttribute(name, value) { this[name] = value; }
    addEventListener(name, fn) { this.events[name] = fn; }
    trigger(name = 'click') { this.events[name]({ preventDefault() {} }); }
    focus() {}
    get text() { return this.textContent + this.children.map(x => x.text).join(''); }
  }
  const ids = new Map([...html.matchAll(/ id="([^"]+)"/g)].map(m => [m[1], new Element()]));
  const get = id => ids.get(id);
  get('samples').textContent = data;
  const document = { getElementById: get, createElement: () => new Element() };
  runInNewContext(script, { document }, { timeout: 2000 });
  return get;
}

test('all snapshots use real issue text, source lines and test files from the store', () => {
  const source = read('src/fixture.rs');
  const tasks = read('src/evaluate.rs');
  const files = new Map([...source.matchAll(/"([^"\n]+\.(?:rs|md))",\s*("(?:[^"\\]|\\.)*"),/g)]
    .map(m => [m[1], JSON.parse(m[2]).trimEnd().split('\n')]));
  assert.equal(files.size, 16);
  assert.equal(samples.length, 3);
  for (const sample of samples) {
    assert.ok(tasks.includes('issue: "' + sample.issue + '"'));
    assert.deepEqual(sample.src, files.get(sample.test));
    for (const [path, score, lines] of sample.rank) {
      assert.ok(Number(score) > 0);
      for (const [number, text] of lines) assert.equal(files.get(path)[number - 1].trim(), text);
    }
    assert.ok(sample.edit.add.every(line => !sample.src.includes(line)));
  }
});

test('evidence and aliases are literal text, including Rust generics', () => {
  assert.doesNotMatch(script, /innerHTML|insertAdjacentHTML|fetch\(|localStorage|document\.write/);
  const el = open();
  assert.match(el('evidence').text, /&mut Vec<LedgerEntry>/);
  el('files').children[1].trigger();
  assert.equal(el('path').textContent, 'docs/guide.md');
  el('who').value = '  <reviewer>  ';
  el('decision').trigger('submit');
  assert.ok(el('log').text.includes('<reviewer> approved'));
});

for (const [index, sample] of samples.entries()) {
  test(sample.label + ' changes the working copy exactly once and only after approval', () => {
    const el = open();
    const contents = () => el('code').children.map(row => row.children.at(-1).textContent);
    el('issues').children[index].trigger();
    assert.equal(el('target').text, sample.test);
    el('working').trigger();
    assert.deepEqual(contents(), sample.src);
    el('who').value = '   ';
    el('decision').trigger('submit');
    assert.equal(el('status').text, 'Proposed');
    el('apply').trigger();
    assert.deepEqual(contents(), sample.src);
    el('who').value = 'Ava';
    el('decision').trigger('submit');
    assert.equal(el('status').text, 'Approved');
    assert.deepEqual(contents(), sample.src);
    el('apply').trigger();
    const expected = sample.src.slice();
    expected.splice(sample.edit.line - 1, sample.edit.remove, ...sample.edit.add);
    assert.deepEqual(contents(), expected);
    el('apply').trigger();
    assert.deepEqual(contents(), expected);
    assert.equal(el('counts').text, 'Blocked 2 · Applied 1');
    el('diff').trigger();
    assert.equal(el('code').children.filter(x => x.className.endsWith('add')).length, sample.edit.add.length);
    assert.equal(el('code').children.filter(x => x.className.endsWith('remove')).length, sample.edit.remove);
  });
}

test('rejection blocks apply, and another issue cannot inherit approval', () => {
  const el = open();
  el('who').value = 'Ava';
  el('decision').trigger('submit');
  el('issues').children[1].trigger();
  assert.equal(el('status').text, 'Proposed');
  assert.equal(el('who').value, '');
  el('who').value = 'Alex';
  el('reject').trigger();
  el('apply').trigger();
  assert.equal(el('status').text, 'Rejected');
  assert.equal(el('counts').text, 'Blocked 1 · Applied 0');
  el('reset').trigger();
  assert.equal(el('status').text, 'Proposed');
  assert.equal(el('counts').text, 'Blocked 0 · Applied 0');
  el('issues').children[0].trigger();
  assert.equal(el('status').text, 'Approved');
});

test('each diff reconstructs both the fixture and the proposed file', () => {
  const el = open();
  for (const [index, sample] of samples.entries()) {
    el('issues').children[index].trigger();
    const rows = el('code').children;
    const without = kind => rows.filter(row => !row.className.endsWith(kind))
      .map(row => row.children.at(-1).textContent);
    const expected = sample.src.slice();
    expected.splice(sample.edit.line - 1, sample.edit.remove, ...sample.edit.add);
    assert.deepEqual(without('add'), sample.src);
    assert.deepEqual(without('remove'), expected);
    if (sample.test === 'tests/payments_tests.rs') {
      const source = expected.join('\n');
      assert.doesNotMatch(source, /\bmoney\(/);
      assert.match(source, /store::money::Money \{ cents \}/);
      assert.match(source, /balance_of\(&entries, "sales"\), 300/);
    }
  }
});
