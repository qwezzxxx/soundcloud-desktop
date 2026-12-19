const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync(require.resolve('../ui/lyric_search.js'), 'utf8');
const lyrics = vm.runInNewContext(source + '\nLyricSearch');
const find = (text, query) => lyrics.match(text, lyrics.words(query));

test('matches Cyrillic across lines and ignores timing, case and punctuation', () => {
  const match = find('[00:23.1]Ещё один\n[00:25.5]<00:26.3>тихий день', 'ЕЩЕ, один тихий');
  assert.equal(match.excerpt, 'Ещё один тихий');
  assert.equal(match.skipped, 0);
  assert.equal(find('[00:01.00] Дождь', '00 01'), null);
});

test('allows two missing words but prefers the exact phrase', () => {
  const text = 'ветер между двух домов стих';
  assert.equal(find(text, 'ветер домов стих').skipped, 2);
  assert.equal(find(text + '\nветер домов стих', 'ветер домов стих').skipped, 0);
  assert.equal(find(text, 'стих домов ветер'), null);
  assert.equal(find(text, 'ветер стих'), null);
  assert.equal(find(text, 'ветер'), null);
});

test('handles apostrophes without matching word fragments', () => {
  assert.equal(find("Don’t stop", 'dont stop').skipped, 0);
  assert.equal(find('walking home', 'king home'), null);
});

test('merges catalogue results without repeating artist/title pairs', () => {
  const a = { id: 1, title: 'Всё', artist: 'Лето' };
  const b = { id: 2, title: 'ВСЕ!', artist: 'лето' };
  const c = { ...a, id: 3, artist: 'Зима' };
  const results = lyrics.candidates([a, c], [b]);
  assert.deepEqual(Array.from(results, track => track.id), [1, 3]);
});
