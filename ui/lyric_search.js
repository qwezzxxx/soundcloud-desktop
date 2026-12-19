// Phrase matching is independent of the playback queue and karaoke timing.
const LyricSearch = (() => {
  function words(value) {
    return String(value || '').normalize('NFKC').toLowerCase().replace(/ё/g, 'е')
      .replace(/['’ʼ]/g, '').match(/[\p{L}\p{N}]+/gu) || [];
  }

  function match(text, query) {
    if (!text || query.length < 2) return null;
    const tokens = String(text).replace(/\[[^\]\n]*\]|<\d+:[\d.:]+>/g, ' ')
      .match(/[\p{L}\p{N}]+(?:['’ʼ][\p{L}\p{N}]+)*/gu) || [];
    const normalized = tokens.map(token => words(token)[0]);
    // Allow a couple of forgotten words, retaining order and preferring exact lines.
    const gap = query.length >= 3 ? 2 : 0;
    let best = null;
    for (let i = 0; i < normalized.length; i++) {
      if (normalized[i] !== query[0]) continue;
      let j = i + 1, k = 1;
      while (k < query.length && j < normalized.length && j < i + query.length + gap) {
        if (normalized[j++] === query[k]) k++;
      }
      if (k !== query.length) continue;
      const skipped = j - i - query.length;
      if (best && best.skipped <= skipped) continue;
      best = { skipped, excerpt: tokens.slice(i, j).join(' ') };
      if (!skipped) break;
    }
    return best;
  }

  function key(track) {
    return words(track.artist).join(' ') + '|' + words(track.title).join(' ');
  }

  function candidates(first, second) {
    const bySong = new Map();
    for (let i = 0; i < Math.max(first.length, second.length); i++) {
      for (const track of [first[i], second[i]]) {
        if (!track?.id || !track.artist || !track.title) continue;
        const id = key(track);
        if (!bySong.has(id)) bySong.set(id, track);
      }
    }
    return [...bySong.values()].slice(0, 6);
  }

  function phrase(value) {
    if (value.length > 200 || /^(?:[a-z][\w+.-]*:|www\.|(?:[\w-]+\.)+[a-z]{2,}(?:\/|$))/i.test(value)) return null;
    const text = value.replace(/[«»“”"]/g, '').replace(/\s+/g, ' ').trim();
    const tokens = words(text);
    return tokens.length >= 2 ? { text, words: tokens } : null;
  }

  function merge(tracks, matches) {
    const excerpts = new Map();
    if (!matches.length) return { tracks, excerpts };
    const bySong = new Map();
    for (const track of tracks) {
      const id = key(track);
      if (!bySong.has(id)) bySong.set(id, track);
    }
    const promoted = new Set();
    for (const match of [...matches].sort((a, b) => a.skipped - b.skipped)) {
      const id = key(match.track);
      if (promoted.has(id)) continue;
      promoted.add(id);
      excerpts.set(bySong.get(id) || match.track, match.excerpt);
    }
    return { tracks: [...excerpts.keys(), ...tracks.filter(t => !promoted.has(key(t)))], excerpts };
  }

  return { words, match, key, candidates, phrase, merge };
})();
