const { test } = require('node:test');
const assert = require('node:assert/strict');
const wave = require('../ui/wave_engine.js');

function song(id, genre, tag_list = '', title = 'Song ' + id) {
  return { id, genre, tag_list, title, artist: 'Artist ' + id, duration_ms: 180000, playback_count: 6000, likes_count: 150 };
}

const cheerful = song(1, 'Dance & EDM', 'sad party', 'Печаль');
const unknown = song(2, 'Pop');
const sad = song(3, 'Indie Rock', 'melancholy');
const profile = wave.buildTasteProfile([song(4, 'Indie Rock', 'sad')], [], []);

test('cheerful and club cues override conflicting sad labels', () => {
  for (const track of [
    cheerful, song(5, 'dancepop', 'sad'), song(6, 'Поп', 'пати грусть'),
    song(7, 'Фонк', 'грустный'), song(8, 'Pop', 'emo', 'Весёлое лето'),
    song(9, 'sadcore', 'spedup'), song(10, 'Hip Hop', 'sad goodvibes')
  ]) assert.equal(wave.matchesWaveMood(track, 'sad'), false, track.genre);
});

test('recognizes melancholy subgenres without treating all rock as sad', () => {
  for (const track of [sad, song(5, 'Post-Punk', 'меланхолия'), song(6, 'Shoegaze', 'ambient'),
    song(7, 'Slowcore'), song(8, 'эмо', 'одиночество')]) {
    assert.equal(wave.matchesWaveMood(track, 'sad'), true, track.genre);
  }
  for (const track of [unknown, song(9, 'Indie Rock'), song(10, 'Pop', '', 'Ночь')]) {
    assert.equal(wave.matchesWaveMood(track, 'sad'), false);
  }
});

test('seeds and search terms respect the mood even with mostly dance likes', () => {
  const dance = [cheerful, song(5, 'House'), song(6, 'Party'), song(7, 'Techno')];
  const danceProfile = wave.buildTasteProfile(dance, [], []);
  assert.deepEqual(wave.selectTasteSeeds(danceProfile, 'sad'), []);
  const mixed = wave.buildTasteProfile([...dance, sad], [], []);
  assert.deepEqual(wave.selectTasteSeeds(mixed, 'sad'), [sad]);
  const queries = wave.buildTasteSearchQueries(mixed, 'sad');
  assert.match(queries[0], /indie rock/);
  assert.doesNotMatch(queries.join(' '), /dance|house|party|techno/);
});

test('prewarmed, instant and replenished queues apply the same mood threshold', async () => {
  const list = [cheerful, unknown, sad];
  const cache = { getRelatedSources: () => [{ list, key: 'rel:4', isRelated: true }] };
  assert.deepEqual(wave.buildInstantWaveQueue({ profile, mood: 'sad', cache }), [sad]);
  assert.deepEqual(wave.blendDiscoveryWithFavorites(list, profile, 'sad', 16), [sad]);
  const api = { getRelatedTracks: async () => list, searchTracks: async () => list };
  const { ranked } = await wave.collectWaveCandidates({ profile, mood: 'sad', api, isReplenish: true });
  assert.deepEqual(ranked, [sad]);
});

test('an empty or refreshed wave never falls back to unrelated tracks', async () => {
  const api = { getRelatedTracks: async () => [cheerful, unknown], searchTracks: async () => [unknown] };
  for (const refreshSongKeys of [null, new Set()]) {
    const { ranked } = await wave.collectWaveCandidates({ profile, mood: 'sad', api, refreshSongKeys });
    assert.deepEqual(ranked, []);
  }
  const { ranked } = await wave.collectWaveCandidates({ profile, mood: 'all', api });
  assert.ok(ranked.includes(unknown));
});

test('relaxing history can still return a matching older track', async () => {
  const api = { getRelatedTracks: async () => [sad, unknown], searchTracks: async () => [] };
  const { ranked } = await wave.collectWaveCandidates({
    profile, mood: 'sad', api, recentPlayedIds: new Set(['3']), refreshSongKeys: new Set()
  });
  assert.deepEqual(ranked, [sad]);
});

test('calm and energetic stay distinct and general sections retain untagged songs', () => {
  const ambient = song(20, 'Ambient');
  const party = song(21, 'Techno', 'party');
  assert.ok(wave.matchesWaveMood(ambient, 'calm'));
  assert.ok(wave.matchesWaveMood(party, 'energetic'));
  assert.ok(!wave.matchesWaveMood(ambient, 'energetic'));
  assert.ok(!wave.matchesWaveMood(party, 'calm'));
  for (const mood of ['new', 'all', 'favorites']) assert.ok(wave.matchesWaveMood(unknown, mood));
});

test('selected moods alternate with favorites in selection order on start and refill', async () => {
  const liked = Array.from({ length: 9 }, (_, i) => song(200 + i, 'Hip Hop'));
  const candidates = ['Techno', 'Ambient', 'Slowcore'].flatMap((genre, moodIndex) =>
    Array.from({ length: 12 }, (_, i) => song(300 + moodIndex * 12 + i, genre))
  );
  const selection = ['energetic', 'favorites', 'calm', 'sad'].reduce(wave.toggleWaveMood, 'all');
  assert.equal(selection, 'energetic+favorites+calm+sad');
  assert.equal(wave.toggleWaveMood(selection, 'calm'), 'energetic+favorites+sad');
  assert.equal(wave.toggleWaveMood(selection, 'all'), 'all');

  const api = { getRelatedTracks: async () => [], searchTracks: async () => candidates };
  const options = { profile: wave.buildTasteProfile(liked, [], []), api, cache: wave.createWaveCache() };
  const first = await wave.buildMixedWaveQueue(selection, 6, options);
  const next = await wave.buildMixedWaveQueue(selection, 6, {
    ...options,
    isReplenish: true,
    seenIds: new Set(first.map(track => String(track.id))),
    recentSongKeys: wave.collectSongKeys(first)
  });
  for (const queue of [first, next]) {
    assert.deepEqual(queue.map(track => track.genre), ['Techno', 'Hip Hop', 'Ambient', 'Hip Hop', 'Slowcore', 'Hip Hop']);
  }
  assert.equal(new Set([...first, ...next].map(track => track.id)).size, 12);
});

test('previous wave keeps its queue, selected modes, track and position across serialized sessions', () => {
  const queue = [cheerful, unknown, sad];
  const snapshot = wave.createWaveResume({
    isWaveActive: true,
    currentStationUrn: 'my_wave',
    waveActiveMood: 'energetic+favorites+sad',
    queue,
    track: { ...unknown, waveform_url: 'waveform.json' },
    trackIndex: 0,
    currentTime: 46.25
  });
  const restored = wave.createWaveResume(JSON.parse(JSON.stringify(snapshot)));
  assert.deepEqual(restored.queue.map(track => track.id), [1, 2, 3]);
  assert.equal(restored.trackIndex, 1);
  assert.equal(restored.queue[1].waveform_url, 'waveform.json');
  assert.equal(restored.currentTime, 46.25);
  assert.equal(restored.waveActiveMood, 'energetic+favorites+sad');
  assert.equal(wave.createWaveResume({ ...snapshot, currentStationUrn: '42' }), null);
});
