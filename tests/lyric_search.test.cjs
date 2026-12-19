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

test('automatic search accepts phrases and skips direct links and single words', () => {
  assert.equal(lyrics.phrase('«облака   плывут»').text, 'облака плывут');
  for (const q of ['ночь', 'https://soundcloud.com/user/song', 'on.soundcloud.com/abc', 'a '.repeat(101)]) {
    assert.equal(lyrics.phrase(q), null);
  }
});

test('verified lines promote an existing track without replacing playback metadata', () => {
  const ordinary = { id: 1, title: 'Вечер', artist: 'Лето' };
  const playable = { id: 2, title: 'Всё', artist: 'Дождь', provider: 'soundcloud' };
  const other = { id: 3, title: 'Все', artist: 'Дождь', provider: 'yandex' };
  const local = { id: 4, title: 'Волны', artist: 'Закат' };
  const results = lyrics.merge([ordinary, playable, other], [
    { track: local, skipped: 1, excerpt: 'облака над крышей' },
    { track: other, skipped: 0, excerpt: 'облака плывут' }
  ]);
  assert.deepEqual(Array.from(results.tracks), [playable, local, ordinary]);
  assert.equal(results.excerpts.get(playable), 'облака плывут');
  assert.equal(results.excerpts.has(ordinary), false);
  assert.equal(lyrics.merge([ordinary], []).tracks[0], ordinary);
});
