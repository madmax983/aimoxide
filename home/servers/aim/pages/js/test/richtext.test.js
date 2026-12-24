import assert from 'node:assert/strict';
import { test } from 'node:test';
import { safeHref, tokenize } from '../richtext.js';
import { SMILEYS } from '../smileys.js';

const kinds = (text) => tokenize(text).map((t) => (t.type === 'text' ? t.text : `[${t.name ?? t.href}]`));
const smileys = (text) => tokenize(text).filter((t) => t.type === 'smiley').map((t) => t.name);

test('plain text is one token', () => {
  assert.deepEqual(tokenize('hello\n<b>world</b> &amp;'), [{ type: 'text', text: 'hello\n<b>world</b> &amp;' }]);
  assert.deepEqual(tokenize(''), []);
});

test('every code of every smiley is recognised', () => {
  for (const { name, codes } of SMILEYS) for (const code of codes) assert.deepEqual(smileys(`so ${code} yes`), [name], code);
});

test('smileys next to words and each other', () => {
  assert.deepEqual(kinds('hi:-) there'), ['hi', '[smile]', ' there']);
  assert.deepEqual(kinds('hi:):('), ['hi', '[smile]', '[frown]']);
  assert.deepEqual(kinds('O:-) >:o :o'), ['[angel]', ' ', '[yell]', ' ', '[surprise]']);
  assert.deepEqual(kinds('helloO:-)'), ['helloO', '[smile]']);
});

test('things that only look like smileys', () => {
  for (const text of ['foo:Path', 'C:\\dir', 'C:\\', '1<3', 'x<3', '<34', 'see 2:(', 'std::Option', 'a:Dog', 'and/or', '10:/', 'file:///etc']) {
    assert.deepEqual(smileys(text), [], text);
  }
});

test('links', () => {
  assert.deepEqual(tokenize('see http://example.com/a?b=1&c=2, ok'), [
    { type: 'text', text: 'see ' },
    { type: 'link', text: 'http://example.com/a?b=1&c=2', href: 'http://example.com/a?b=1&c=2' },
    { type: 'text', text: ', ok' },
  ]);
  assert.deepEqual(kinds('(https://e.example/x)'), ['(', '[https://e.example/x]', ')']);
  assert.deepEqual(kinds('https://e.example/x_(y).'), ['[https://e.example/x_(y)]', '.']);
  assert.deepEqual(kinds('HTTP://E.example/'), ['[http://e.example/]']);
  assert.deepEqual(kinds('http://a.example http://b.example :-)'), ['[http://a.example/]', ' ', '[http://b.example/]', ' ', '[smile]']);
});

test('no smileys inside links', () => {
  assert.deepEqual(kinds('http://e.example/:-)x'), ['[http://e.example/:-)x]']);
});

test('only http and https, and nothing that misleads', () => {
  for (const text of ['javascript:alert(1)', 'data:text/html,x', 'ftp://e.example', 'xhttp://e.example', 'http://', 'https://?', 'http://bank.example@evil.example/', 'http://u:p@evil.example/']) {
    assert.ok(tokenize(text).every((t) => t.type !== 'link'), text);
  }
  assert.equal(safeHref('javascript:alert(1)//http://x'), null);
});

test('direction overrides and quotes end a link', () => {
  assert.equal(tokenize('http://e.example/\u202egpj.exe')[0].href, 'http://e.example/');
  assert.equal(tokenize('http://e.example/"onclick=1')[0].href, 'http://e.example/');
});

test('the tokens add up to the text', () => {
  const pieces = [':-)', ' ', 'http://a.example/(', ')', 'x', '<3', ':', '/', '%n', '\n', 'O', '>:o', '.', '8-)'];
  let seed = 7;
  for (let i = 0; i < 500; i += 1) {
    let text = '';
    for (let j = 0; j < 12; j += 1) {
      seed = (seed * 48_271) % 2_147_483_647;
      text += pieces[seed % pieces.length];
    }
    assert.equal(tokenize(text).map((t) => t.text).join(''), text);
  }
});
