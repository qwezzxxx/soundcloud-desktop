(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module.exports) {
    module.exports = api;
  }
  if (root) {
    root.WaveEngine = api;
  }
})(typeof globalThis !== 'undefined' ? globalThis : this, function () {
  'use strict';

  const WAVE_MOODS = ['all', 'energetic', 'calm', 'sad', 'favorites', 'new'];

  const GENERIC_GENRES = new Set([
    '', 'music', 'other', 'soundcloud', 'youtube', 'yandex', 'spotify',
    'unknown', 'audio', 'none', 'all'
  ]);

  const STOP_TOKENS = new Set([
    'the', 'and', 'for', 'with', 'from', 'this', 'that', 'you', 'your', 'are',
    'feat', 'prod', 'official', 'audio', 'track', 'song', 'music', 'version',
    'edit', 'mix', 'original', 'full', 'free', 'new', 'type', 'beat', 'beats',
    'что', 'это', 'как', 'для', 'или', 'без', 'под', 'про', 'при', 'мои', 'мой',
    'твоя', 'твой', 'меня', 'тебя', 'трек', 'песня', 'звук', 'сниппет'
  ]);

  const AI_GENERATOR_RE = /\b(?:suno(?:\.ai|\.com|ai|music)?|udio(?:\.ai|\.com|ai|music)?|soundraw|boomy|aimusic|aiva|mubert|riffusion|sonauto|producer\.ai|musicgen|audiocraft|stableaudio|stable audio|elevenlabs|loudly|beatoven|soundful|ace-step|acestep|kits\.ai|weights\.gg|chatgpt|openai|midjourney)\b/i;
  const AI_COVER_RE = /\b(?:rvc|diff-svc|so-vits(?:-svc)?|voice model|ai[- ]?cover|ai[- ]?version|ai[- ]?remake|ai[- ]?remix|ai[- ]?mashup|ai[- ]?duet|ai[- ]?feat)\b/i;
  const AI_EN_PHRASE_RE = /\b(?:ai[- ]?generated|generated (?:by|with|in|using) ai|created (?:by|with|in|using) ai|made (?:by|with|in|using) ai|powered by ai|text[- ]?to[- ]?music|ai[- ]?vocals?|ai[- ]?song|ai[- ]?music|ai[- ]?track|ai[- ]?rap|ai[- ]?beat|ai[- ]?phonk|ai[- ]?rock|ai[- ]?pop|ai[- ]?lo-?fi|ai[- ]?jazz|ai[- ]?metal|ai[- ]?artist|ai[- ]?band|ai[- ]?singer|ai[- ]?voice|ai[- ]?slop|neural[- ]?music)\b/i;
  const AI_PROMPT_LEAK_RE = /(?:made|created|generated)\s+(?:in|with|by|using)\s+(?:suno|udio|riffusion|ai)\b|(?:^|\n)\s*(?:style of music|prompt)\s*:/im;
  const AI_BRACKET_RE = /(?:^|[\s|/\\-])(?:\[(?:ai|ии)\]|[(](?:ai|ии)[)])(?:$|[\s|/\\-])/iu;
  const AI_RU_PHRASE_RE = /(?:^|[^\p{L}\p{N}])(?:нейросет\p{L}*|нейромузык\p{L}*|нейрокавер\p{L}*|нейро\s+кавер\p{L}*|нейротрек\p{L}*|нейро\s+трек\p{L}*|нейропесн\p{L}*|нейрохит\p{L}*|нейрорэп\p{L}*|нейрореп\p{L}*|нейрофонк\p{L}*|нейроартист\p{L}*|нейробэнд\p{L}*|сгенерирован\p{L}*|создано\s+(?:ии|нейросет\p{L}*)|генерация\s+ии|искусственн\p{L}*\s+интеллект\p{L}*|ии[- ]?вокал|ии[- ]?кавер|ии[- ]?трек|ии[- ]?верси\p{L}*|ии[- ]?музык\p{L}*|ии[- ]?артист|кавер\s+ии)(?:$|[^\p{L}\p{N}])/iu;
  const AI_HASHTAG_RE = /(?:^|\s)#(?:suno|udio|sunoai|udioai|ai|aimusic|aigenerated|aicover|aivoice|aivocals|aisong|neural|нейросеть|нейромузыка|нейрокавер|нейротрек|ии|иикавер|иимузыка)\b/iu;
  const AI_GENRE_EXACT_RE = /^(?:ai|ai music|ai generated|suno|udio|нейросеть|ии)$/i;
  const AI_ARTIST_RE = /^(?:suno|udio|ai[-_](?:music|cover|song|track|gen|bot|slop|band|artist)|.*[ _-]suno$|.*[ _-]udio$|suno[ _-].*|udio[ _-].*|ai\s*covers?|нейромузык.*|нейрокавер.*)/iu;
  const AI_HANDLE_RE = /(?:^|[-_])(?:suno|udio|aicover|aimusic|aigen|нейро)(?:$|[-_0-9])/iu;

  const SAD_STRONG_RE = /(?:^| )(?:sad(?:core|rap|ness|song|songs|vibes)?|emotrap|emorap|sorrow|melanchol(?:y|ic|ia)|emo|midwest emo|depress(?:ed|ing|ion|ive)?|heartbrok(?:en|e)|heartbreak|heartache|breakup|lonely|loneliness|solitude|despair|tears|teardrop\w*|crying|cry|miss you|grief|grieving|miserable|regret|gloom|slowcore|restless dreams|bittersweet|suffering|dsbm|doomer|груст\p{L}*|печал\p{L}*|тоск\p{L}*|меланхол\p{L}*|одинок\p{L}*|слез\p{L}*|разбит\p{L}*|угаса\p{L}*|пустот\p{L}*|депресс\p{L}*|ностальг\p{L}*|апати\p{L}*|расставан\p{L}*|одиночеств\p{L}*|тлен|безнадег\p{L}*|скуча\p{L}*|проща\p{L}*|разлук\p{L}*|воспоминан\p{L}*)(?: |$)/u;
  const SAD_TITLE_RE = /(?:^| )(?:alone|broken|hurt|pain|empty|emptiness|numb|dead inside|боль|ранен\p{L}*|погиб\p{L}*)(?: |$)/u;
  const SAD_SOFT_RE = /(?:^| )(?:shoegaze|post ?punk|witch ?house|darkwave|coldwave|пост ?панк|лирик\p{L}*|душевн\p{L}*|думер\p{L}*|мрак|холод\p{L}*|осен\p{L}*|дожд\p{L}*|тишин\p{L}*|ноч\p{L}*)(?: |$)/u;

  const CALM_STRONG_RE = /(?:^| )(?:calm|relax(?:ing|ation)?|peaceful|ambient|chill(?:hop|out|wave)?|downtempo|lofi|lo fi|smooth jazz|jazz|soul|sleep|soft|gentle|quiet|serene|meditat\p{L}*|study|rain|dream pop|bedroom pop|ethereal|acoustic|piano|instrumental|vaporwave|trip hop|bossa|folk|classical|спокой\p{L}*|расслаб\p{L}*|уют\p{L}*|тихо|тишин\p{L}*|сон|медляк\p{L}*|атмосфер\p{L}*|лампов\p{L}*)(?: |$)/u;
  const CALM_SOFT_RE = /(?:^| )(?:slowed|reverb|slow|night|ноч\p{L}*)(?: |$)/u;

  const ENERGETIC_HARD_RE = /(?:^| )(?:phonk|фонк|драм энд бейс|днб|техно|хардстайл|хардкор|спидап|ускоренн\p{L}*|drift phonk|brazilian phonk|funk carioca|memphis|dnb|drum and bass|breakcore|lolicore|hardcore|hardstyle|hardbass|харбас|rave|techno|trance|edm|bass house|tech house|slap house|big room|rage|drill|hoodtrap|trap metal|hyperpop|glitchcore|jumpstyle|dubstep|riddim|cyberpunk|synthwave|metal|punk|pop punk|jersey club|sped ?up|speed ?up|nightcore|boosted|bass boosted|distortion|banger|workout|gym|бодр\p{L}*|энерг\p{L}*|кач\p{L}*|качает|драйв\p{L}*|рейв\p{L}*|разгон\p{L}*|басс\p{L}*|агрессив\p{L}*|клубняк\p{L}*|в машину|для машины|для зала)(?: |$)/u;
  const ENERGETIC_SOFT_RE = /(?:^| )(?:dance(?:pop|core)?|eurodance|clubmix|slaphouse|dancefloor|popdance|club|party|house|electro|rock|fast|hype|energy|fitness|running|дискотек\p{L}*|бас)(?: |$)/u;
  const HAPPY_RE = /(?:^| )(?:happy|upbeat|uplifting|joyful|cheerful|feel ?good|good ?vibes|positive|festive|celebration|fun|party|пати|бодряк|зажигательн\p{L}*|задорн\p{L}*|угар\p{L}*|прикол\p{L}*|юмор|денс|дэнс|smile|sunny|sunshine|summer|disco|funk|funky|afrobeat|reggaeton|dancehall|tropical|bounce|groovy|groove|весел\p{L}*|радост\p{L}*|позитив\p{L}*|улыб\p{L}*|праздник\p{L}*|туса|тусов\p{L}*|вечеринк\p{L}*|кайф\p{L}*|танц\p{L}*|диско\p{L}*|солн\p{L}*|летн\p{L}*|лето)(?: |$)/u;

  const FALLBACK_MOOD_QUERIES = {
    energetic: ['drum and bass', 'phonk', 'electronic dance', 'breakcore', 'hyperpop'],
    calm: ['ambient chill', 'lofi chillhop', 'dream pop', 'acoustic indie', 'chillout'],
    sad: ['slowcore', 'sad indie', 'melancholy acoustic', 'sad emo rap', 'melancholic shoegaze'],
    new: ['indie electronic', 'underground hip hop', 'alternative', 'new wave'],
    all: ['electronic', 'indie alternative', 'hip hop', 'dream pop']
  };

  function normalizeWaveMood(mood) {
    return WAVE_MOODS.includes(mood) ? mood : 'all';
  }

  function waveSelectionMoods(selection) {
    const moods = typeof selection === 'string'
      ? [...new Set(selection.split('+').filter(mood => mood !== 'all' && WAVE_MOODS.includes(mood)))]
      : [];
    return moods.length ? moods : ['all'];
  }

  function toggleWaveMood(selection, mood) {
    if (mood === 'all') return 'all';
    const moods = waveSelectionMoods(selection).filter(item => item !== 'all');
    const next = moods.includes(mood) ? moods.filter(item => item !== mood) : [...moods, mood];
    return waveSelectionMoods(next.join('+')).join('+');
  }

  function interleaveWaveMoods(selection, pools, limit) {
    const moods = waveSelectionMoods(selection).filter(mood => pools.get(mood)?.length);
    const alternateFavorites = moods.length > 1 && moods.includes('favorites');
    const cycle = alternateFavorites
      ? moods.filter(mood => mood !== 'favorites').flatMap(mood => [mood, 'favorites'])
      : moods;
    if (!cycle.length) return [];

    const positions = new Map(moods.map(mood => [mood, 0]));
    const ids = new Set();
    const songs = new Set();
    const queue = [];
    while (queue.length + cycle.length <= limit) {
      const round = [];
      for (const mood of cycle) {
        const pool = pools.get(mood);
        let index = positions.get(mood);
        while (index < pool.length) {
          const track = pool[index++];
          const id = String(track.id);
          if (ids.has(id) || hasMatchingSongKey(track, songs)) continue;
          ids.add(id);
          addTrackSongKeys(track, songs);
          round.push(track);
          break;
        }
        positions.set(mood, index);
      }
      if (round.length < cycle.length) return queue.length ? queue : round;
      queue.push(...round);
    }
    return queue;
  }

  function createWaveResume(session, dislikes) {
    if (session?.currentStationUrn !== 'my_wave' || !session.isWaveActive) return null;
    const savedQueue = Array.isArray(session.queue) ? [...session.queue] : [];
    const trackId = session.track?.id ?? session.trackId ?? savedQueue[session.trackIndex]?.id;
    let index = trackId == null ? -1 : savedQueue.findIndex(track => String(track?.id) === String(trackId));
    if (session.track?.id != null) {
      if (index < 0) index = savedQueue.push(session.track) - 1;
      else savedQueue[index] = { ...savedQueue[index], ...session.track };
    }
    const queue = [];
    let trackIndex = 0;
    let currentTime = 0;
    savedQueue.forEach((track, i) => {
      if (track?.id == null || isDislikedTrack(track, dislikes)) return;
      if (i < index) trackIndex++;
      if (i === index) currentTime = Math.max(0, Number(session.currentTime) || 0);
      queue.push(track);
    });
    if (!queue.length) return null;
    trackIndex = Math.min(trackIndex, queue.length - 1);
    return {
      currentStationUrn: 'my_wave',
      isWaveActive: true,
      queue,
      trackIndex,
      currentTime,
      waveActiveMood: waveSelectionMoods(session.waveActiveMood || session.waveCurrentMood).join('+'),
      isShuffle: Boolean(session.isShuffle),
      shufflePlayedTrackIds: Array.isArray(session.shufflePlayedTrackIds) ? session.shufflePlayedTrackIds : [],
      savedAt: session.savedAt
    };
  }

  async function buildMixedWaveQueue(selection, limit, options) {
    const moods = waveSelectionMoods(selection).filter(mood => mood !== 'favorites' || options.profile.likedTracks.length);
    const pools = await Promise.all(moods.map(async mood => {
      const { ranked, reusedHistory } = await collectWaveCandidates({ ...options, mood });
      const tracks = blendDiscoveryWithFavorites(ranked, options.profile, mood, limit, {
        ...options,
        recentPlayedIds: reusedHistory ? options.seenIds : options.recentPlayedIds,
        recentSongKeys: reusedHistory ? options.refreshSongKeys : options.recentSongKeys,
        allowCycle: false
      });
      return [mood, tracks];
    }));
    return interleaveWaveMoods(selection, new Map(pools), limit);
  }

  function waveMetadataText(value) {
    return String(value || '')
      .normalize('NFKC')
      .toLowerCase()
      .replace(/ё/g, 'е')
      .replace(/[^\p{L}\p{N}]+/gu, ' ')
      .trim();
  }

  function waveArtistKey(track) {
    return String(track?.artist || '').normalize('NFKC').trim().toLowerCase();
  }

  const EDIT_REUPLOAD_RE = /\b(?:slowed|sped\s*up|speed\s*up|reverb|nightcore|bass\s*boosted|best\s*part|loop|muffled|8d\s*audio)\b/i;
  const TITLE_NOISE_BRACKET_RE = /\s*[\[(][^)\]]*(?:slowed|sped\s*up|speed\s*up|reverb|nightcore|bass\s*boosted|best\s*part|loop|muffled|instrumental|original\s*version|alternate|unreleased|radio\s*version|extended|remaster|prod\.?|feat\.?|ft\.?|w\/|official|audio|video|lyrics|snippet)[^)\]]*[\])]/gi;
  const TITLE_NOISE_TAIL_RE = /\b(?:slowed\s*\+?\s*reverb|slowed\s+down|sped\s*up|speed\s*up|best\s*part(?:\s+loop)?|nightcore|bass\s*boosted|muffled|instrumental|original\s*version|radio\s*version|extended(?:\s+mix)?|reverb|prod\.?\s+by\b.*)$/i;

  function normalizeArtistToken(raw) {
    let clean = String(raw || '')
      .normalize('NFKC')
      .toLowerCase()
      .replace(/ё/g, 'е')
      .replace(/\.radio(?:\s*\d+)?/g, '')
      .replace(/\s*[\[(][^)\]]*[\])]/g, ' ')
      .replace(/#[\p{L}\p{N}_-]+/gu, ' ')
      .replace(/[^\p{L}\p{N}]+/gu, ' ')
      .replace(/\b(?:archive|official|topic)\b/g, ' ')
      .replace(/\s+/g, ' ')
      .trim();
    if (clean === 'tupac' || clean === '2pac shakur') clean = '2pac';
    return clean;
  }

  function stripSongTitleNoise(rawTitle) {
    const cleaned = String(rawTitle || '')
      .normalize('NFKC')
      .replace(/#[\p{L}\p{N}_-]+/gu, ' ')
      .replace(TITLE_NOISE_BRACKET_RE, ' ')
      .replace(/\b(?:feat\.?|ft\.?|prod\.?\s*by)\s+[^-—–]+$/i, ' ')
      .replace(TITLE_NOISE_TAIL_RE, ' ');
    return waveMetadataText(cleaned);
  }

  function splitTitleSegments(rawTitle) {
    return String(rawTitle || '')
      .split(/\s+[-—–]\s+/)
      .map(part => part.trim())
      .filter(Boolean);
  }

  function waveEffectiveArtists(track) {
    const keys = [];
    const add = (raw) => {
      const first = String(raw || '').split(/\s*(?:,|&|×|\bfeat\.?\b|\bft\.?\b|\bw\/)\s*/i)[0];
      const norm = normalizeArtistToken(first || raw);
      if (norm && !keys.includes(norm)) keys.push(norm);
    };
    add(track?.artist);
    const segments = splitTitleSegments(track?.title);
    if (segments.length >= 2) {
      const candidate = segments.length >= 3 ? segments[segments.length - 2] : segments[0];
      if (candidate && candidate.length <= 42) {
        add(candidate);
      }
    }
    return keys;
  }

  function waveSongKeys(track) {
    if (!track) return [];
    const keys = [];
    const addKey = (k) => {
      if (k && !keys.includes(k)) keys.push(k);
    };
    const uploader = normalizeArtistToken(track.artist);
    const rawTitle = String(track.title || '');
    const fullClean = stripSongTitleNoise(rawTitle);
    if (uploader && fullClean) {
      addKey(`${uploader}::${fullClean}`);
    }

    const segments = splitTitleSegments(rawTitle);
    let innerSong = fullClean;
    if (segments.length >= 2) {
      const segArtistRaw = segments[segments.length - 2].split(/\s*(?:,|&|×|\bfeat\.?\b|\bft\.?\b|\bw\/)\s*/i)[0];
      const segArtist = normalizeArtistToken(segArtistRaw);
      const segSong = stripSongTitleNoise(segments[segments.length - 1]);
      if (segArtist && segSong) {
        addKey(`${segArtist}::${segSong}`);
        innerSong = segSong;
      }
      if (segments.length >= 3) {
        const firstArtist = normalizeArtistToken(segments[0]);
        if (firstArtist && segSong) addKey(`${firstArtist}::${segSong}`);
      }
      // Handle "song - artist" titles like "sleepwalking - flawed mangoes (slowed)"
      const leftSong = stripSongTitleNoise(segments[0]);
      const rightArtist = normalizeArtistToken(segments[segments.length - 1].replace(TITLE_NOISE_BRACKET_RE, ''));
      if (leftSong && rightArtist && leftSong.length >= 4) {
        addKey(`${rightArtist}::${leftSong}`);
      }
    }

    if (EDIT_REUPLOAD_RE.test(rawTitle) || innerSong.length >= 18) {
      const baseTitle = innerSong || fullClean;
      if (baseTitle && baseTitle.length >= 9) {
        addKey(`song::${baseTitle}`);
      }
    }
    return keys;
  }

  function waveSongKey(track) {
    return waveSongKeys(track)[0] || '';
  }

  function collectSongKeys(tracks) {
    const keys = new Set();
    for (const track of (Array.isArray(tracks) ? tracks : [])) {
      for (const k of waveSongKeys(track)) {
        keys.add(k);
      }
    }
    return keys;
  }

  function hasMatchingSongKey(track, songKeySet) {
    if (!songKeySet || !songKeySet.size) return false;
    for (const k of waveSongKeys(track)) {
      if (songKeySet.has(k)) return true;
    }
    return false;
  }

  function addTrackSongKeys(track, songKeySet) {
    if (!songKeySet) return;
    for (const k of waveSongKeys(track)) {
      songKeySet.add(k);
    }
  }

  function parseTrackTags(tagList) {
    const raw = String(tagList || '');
    if (!raw.trim()) return [];
    const tags = [];
    const re = /"([^"]+)"|(\S+)/g;
    let match;
    while ((match = re.exec(raw)) !== null) {
      const cleaned = waveMetadataText((match[1] || match[2] || '').replace(/^#+/, ''));
      if (cleaned && !GENERIC_GENRES.has(cleaned)) {
        tags.push(cleaned);
      }
    }
    return tags;
  }

  function waveGenreKey(track) {
    const raw = waveMetadataText(String(track?.genre || '').replace(/^#+/, ''));
    if (!raw || GENERIC_GENRES.has(raw)) return '';
    if (/^(?:hip ?hop(?: rap)?|rap(?: hip ?hop)?)$/.test(raw)) return 'hip hop';
    if (/^(?:drum (?:and )?bass|dnb)$/.test(raw)) return 'drum and bass';
    if (/^(?:dance (?:and )?edm|edm)$/.test(raw)) return 'dance & edm';
    if (/^(?:r ?b(?: soul)?|rnb)$/.test(raw)) return 'r&b';
    if (/^(?:lo ?fi)$/.test(raw)) return 'lofi';
    if (/^(?:post ?punk)$/.test(raw)) return 'post-punk';
    if (/^(?:dream ?pop)$/.test(raw)) return 'dream pop';
    if (/^(?:witch ?house)$/.test(raw)) return 'witch house';
    if (/^(?:cloud ?rap)$/.test(raw)) return 'cloud rap';
    if (/^(?:deep ?house)$/.test(raw)) return 'deep house';
    if (/^(?:hyper ?pop)$/.test(raw)) return 'hyperpop';
    return raw;
  }

  function isAiSlopTrack(track, options) {
    if (!track || track.id == null) return true;
    const allowShort = Boolean(options && options.allowShort);
    if (!allowShort && track.duration_ms && track.duration_ms < 45000) return true;

    const primaryText = [
      track.title,
      track.artist,
      track.author,
      track.genre,
      track.tag_list,
      track.user_permalink,
      track.permalink_url
    ].filter(Boolean).join(' ').toLowerCase();

    const description = String(track.description || '').toLowerCase();
    const fullText = description ? `${primaryText}\n${description}` : primaryText;

    if (AI_GENERATOR_RE.test(fullText)) return true;
    if (AI_COVER_RE.test(fullText)) return true;
    if (AI_EN_PHRASE_RE.test(fullText)) return true;
    if (AI_PROMPT_LEAK_RE.test(fullText)) return true;
    if (AI_BRACKET_RE.test(primaryText)) return true;
    if (AI_RU_PHRASE_RE.test(fullText)) return true;
    if (AI_HASHTAG_RE.test(fullText)) return true;

    const genre = String(track.genre || '').trim().toLowerCase();
    if (genre && AI_GENRE_EXACT_RE.test(genre)) return true;

    const artist = String(track.artist || '').trim().toLowerCase();
    if (artist && AI_ARTIST_RE.test(artist)) return true;

    const userPermalink = String(track.user_permalink || '').trim().toLowerCase();
    if (userPermalink && AI_HANDLE_RE.test(userPermalink)) return true;

    return false;
  }

  function hasEngagementStats(track) {
    return track != null && (typeof track.playback_count === 'number' || typeof track.likes_count === 'number');
  }

  function hasCredibleDiscoveryEngagement(track, options = {}) {
    if (!track || track.id == null) return false;
    if (!hasEngagementStats(track)) return !options.requireStats;

    const plays = Number(track.playback_count || 0);
    const likes = Number(track.likes_count || 0);
    const fromSearch = Boolean(options.fromSearch);
    const freshness = trackFreshnessScore(track);

    const minPlays = options.minPlays ?? (fromSearch ? 500 : (freshness >= 0.45 ? 250 : 80));
    const minLikes = options.minLikes ?? (fromSearch ? 10 : (freshness >= 0.45 ? 6 : 2));

    if (plays < minPlays && likes < Math.max(minLikes * 2, 12)) return false;
    if (likes < minLikes && plays < minPlays * 4) return false;
    return true;
  }

  function isDislikedTrack(track, dislikes) {
    if (!track || track.id == null || !dislikes) return false;
    const sid = String(track.id);
    if (dislikes.trackIds && dislikes.trackIds.has(sid)) return true;
    if (dislikes.songKeys && dislikes.songKeys.size && hasMatchingSongKey(track, dislikes.songKeys)) return true;
    if (dislikes.artistCounts && dislikes.artistCounts.size) {
      const artists = waveEffectiveArtists(track);
      for (const art of artists) {
        if ((dislikes.artistCounts.get(art) || 0) >= 2) return true;
      }
      const primary = waveArtistKey(track);
      if (primary && (dislikes.artistCounts.get(primary) || 0) >= 2) return true;
    }
    return false;
  }

  function getArtistDislikeCount(track, dislikes) {
    if (!track || !dislikes || !dislikes.artistCounts || !dislikes.artistCounts.size) return 0;
    let maxCount = 0;
    for (const art of waveEffectiveArtists(track)) {
      maxCount = Math.max(maxCount, dislikes.artistCounts.get(art) || 0);
    }
    const primary = waveArtistKey(track);
    if (primary) {
      maxCount = Math.max(maxCount, dislikes.artistCounts.get(primary) || 0);
    }
    return maxCount;
  }

  // Compound genres should not inherit the energy of "punk", "house" or "rock".
  function energyText(text) {
    return text.replace(/\b(?:post[ -]?punk|witch house|indie rock|soft rock|slow rock|emo rock|post rock)\b/g, ' ');
  }

  function analyzeTrackMood(track) {
    if (!track || isAiSlopTrack(track, { allowShort: true })) {
      return { energetic: 0, calm: 0, sad: 0, happy: 0, hardEnergetic: false, primary: '' };
    }

    const genre = waveGenreKey(track);
    const tags = parseTrackTags(track.tag_list);
    const title = waveMetadataText(track.title);
    const descSnippet = waveMetadataText(String(track.description || '').slice(0, 220));
    const structured = [waveMetadataText(genre), ...tags].filter(Boolean).join(' ');
    const combined = [structured, title, descSnippet].filter(Boolean).join(' ');

    let energetic = 0;
    let calm = 0;
    let sad = 0;
    let happy = 0;
    let hardEnergetic = false;

    const structuredAndTitle = [structured, title].filter(Boolean).join(' ');
    if (SAD_STRONG_RE.test(structured)) sad += 2;
    else if (SAD_STRONG_RE.test(structuredAndTitle) || SAD_TITLE_RE.test(title)) sad += 1.5;
    else if (SAD_STRONG_RE.test(descSnippet)) sad += 0.7;
    if (SAD_SOFT_RE.test(structuredAndTitle)) sad += 0.5;
    else if (SAD_SOFT_RE.test(descSnippet)) sad += 0.25;

    if (CALM_STRONG_RE.test(structured)) calm += 2;
    else if (CALM_STRONG_RE.test(combined)) calm += 1.5;
    if (CALM_SOFT_RE.test(combined)) calm += 0.8;

    const styleEnergy = energyText(structured);
    const titleEnergy = energyText(title);
    if (ENERGETIC_HARD_RE.test(styleEnergy)) {
      energetic += 2;
      hardEnergetic = true;
    } else if (ENERGETIC_HARD_RE.test(energyText(combined))) {
      energetic += 1.8;
      hardEnergetic = true;
    }
    if (ENERGETIC_SOFT_RE.test(styleEnergy)) energetic += 1.5;
    else if (ENERGETIC_SOFT_RE.test(titleEnergy)) energetic += 0.8;

    if (HAPPY_RE.test(structured)) happy += 2;
    else if (HAPPY_RE.test(combined)) happy += 1.5;

    if (happy > 0) energetic += 1;

    let primary = 'all';
    const top = Math.max(sad, calm, energetic, happy);
    if (top >= 1) {
      if (sad === top) primary = 'sad';
      else if (calm === top) primary = 'calm';
      else if (happy === top) primary = 'happy';
      else primary = 'energetic';
    }

    return { energetic, calm, sad, happy, hardEnergetic, primary };
  }

  function waveTrackMood(track) {
    return analyzeTrackMood(track).primary;
  }

  function waveMoodFit(track, mood) {
    if (!track || isAiSlopTrack(track, { allowShort: true })) return -1;
    const target = normalizeWaveMood(mood);
    if (target === 'all' || target === 'favorites' || target === 'new') return 0;

    const { energetic, calm, sad, happy, hardEnergetic } = analyzeTrackMood(track);

    if (target === 'energetic') {
      if (sad >= 0.8 || calm >= 0.8) return -1;
      if (energetic === 0 && happy === 0 && (calm > 0 || sad > 0)) return -1;
      if (energetic >= 2) return 2;
      if (energetic >= 1 || happy >= 1) return 1;
      return 0;
    }

    if (target === 'calm') {
      if (hardEnergetic) return -1;
      if (energetic >= 0.8 || happy >= 1.2) return -1;
      if (calm >= 2) return 2;
      if (calm >= 1) return 1;
      if (sad >= 1) return 0.5;
      return 0;
    }

    if (target === 'sad') {
      if (hardEnergetic || happy >= 0.8 || energetic >= 0.8) return -1;
      if (sad >= 2) return 2;
      // A subdued genre plus acoustic/ambient cues is stronger than a vague title.
      if (sad >= 0.5 && calm >= 1 && SAD_SOFT_RE.test(waveMetadataText(track.genre))) return 1;
      if (sad >= 1) return 1;
      if (sad >= 0.5 && calm >= 1) return 0.75;
      return 0;
    }

    return 0;
  }

  function extractTitleTokens(track) {
    const raw = waveMetadataText(track?.title);
    if (!raw) return [];
    const tokens = [];
    for (const part of raw.split(' ')) {
      if (part.length < 3 || /^\d+$/.test(part) || STOP_TOKENS.has(part)) continue;
      tokens.push(part);
    }
    return tokens;
  }

  function detectScriptBucket(track) {
    const text = `${track?.title || ''} ${track?.artist || ''}`;
    if (/[а-яё]/i.test(text)) return 'cyrillic';
    if (/[\u3040-\u30ff\u4e00-\u9faf\uac00-\ud7af]/.test(text)) return 'cjk';
    if (/[a-z]/i.test(text)) return 'latin';
    return '';
  }

  function addWeight(map, key, amount) {
    if (!key || !amount) return;
    map.set(key, (map.get(key) || 0) + amount);
  }

  function primaryArtistToken(track) {
    const first = String(track?.artist || '').split(/\s*(?:,|&|×|\bfeat\.?\b|\bft\.?\b|\bw\/)\s*/i)[0];
    return normalizeArtistToken(first || track?.artist);
  }

  function buildTasteProfile(likedTracks, recentlyPlayed, fallbackTracks) {
    const rawLikes = Array.isArray(likedTracks) ? likedTracks : [];
    const validLikes = [];
    const likedIds = new Set();

    for (const track of rawLikes) {
      if (!track || track.id == null || track.liked === false) continue;
      if (isAiSlopTrack(track, { allowShort: true })) continue;
      const sid = String(track.id);
      if (likedIds.has(sid)) continue;
      likedIds.add(sid);
      validLikes.push(track);
    }

    const recentHistory = Array.isArray(recentlyPlayed) ? recentlyPlayed : [];
    const recentTracks = recentHistory
      .map(entry => (entry && entry.track ? entry.track : entry))
      .filter(track => track && track.id != null && !isAiSlopTrack(track, { allowShort: true }));

    const recentWeightById = new Map();
    recentTracks.slice(0, 60).forEach((track, idx) => {
      const sid = String(track.id);
      if (!recentWeightById.has(sid)) {
        recentWeightById.set(sid, Math.max(0.15, 0.55 - idx * 0.008));
      }
    });

    let pool = validLikes;
    if (!pool.length) {
      const seenPool = new Set();
      const mergedFallback = [];
      for (const track of [...recentTracks, ...(Array.isArray(fallbackTracks) ? fallbackTracks : [])]) {
        if (!track || track.id == null || isAiSlopTrack(track, { allowShort: true })) continue;
        const sid = String(track.id);
        if (seenPool.has(sid)) continue;
        seenPool.add(sid);
        mergedFallback.push(track);
      }
      pool = mergedFallback;
    }

    const artistWeights = new Map();
    const userIdWeights = new Map();
    const genreWeights = new Map();
    const tagWeights = new Map();
    const titleTokenWeights = new Map();
    const scriptCounts = new Map();
    const likedUserIds = new Set();
    const likedArtistKeys = new Set();
    const likedArtistTokens = new Set();

    const applyTrackSignals = (track, weight, isLikedSignal = false) => {
      const artistKey = waveArtistKey(track);
      if (artistKey) {
        const entry = artistWeights.get(artistKey) || {
          artistKey,
          name: track.artist || artistKey,
          userId: track.user_id ?? null,
          weight: 0,
          count: 0,
          likedWeight: 0,
          likedCount: 0
        };
        entry.weight += weight;
        entry.count += 1;
        if (isLikedSignal) {
          entry.likedWeight += weight;
          entry.likedCount += 1;
        }
        if (entry.userId == null && track.user_id != null) entry.userId = track.user_id;
        artistWeights.set(artistKey, entry);
      }

      if (isLikedSignal) {
        if (artistKey) likedArtistKeys.add(artistKey);
        const token = primaryArtistToken(track);
        if (token && token.length >= 2) likedArtistTokens.add(token);
        if (track.user_id != null) likedUserIds.add(String(track.user_id));
      }

      if (track.user_id != null) {
        addWeight(userIdWeights, String(track.user_id), weight);
      }

      const genre = waveGenreKey(track);
      if (genre) addWeight(genreWeights, genre, weight);

      for (const tag of parseTrackTags(track.tag_list)) {
        addWeight(tagWeights, tag, weight);
      }

      for (const token of extractTitleTokens(track)) {
        addWeight(titleTokenWeights, token, weight * 0.45);
      }

      const script = detectScriptBucket(track);
      if (script) addWeight(scriptCounts, script, weight);
    };

    const totalPool = Math.max(1, pool.length - 1);
    const poolIsLiked = validLikes.length > 0;
    pool.forEach((track, idx) => {
      const recency = validLikes.length > 1 ? 1.0 - 0.45 * (idx / totalPool) : 1.0;
      const recentBoost = recentWeightById.get(String(track.id)) || 0;
      applyTrackSignals(track, recency + recentBoost, poolIsLiked);
    });

    // Also incorporate recent non-liked listens lightly so current session taste refines recommendations
    if (validLikes.length) {
      recentTracks.slice(0, 20).forEach((track, idx) => {
        if (!likedIds.has(String(track.id))) {
          applyTrackSignals(track, Math.max(0.15, 0.45 - idx * 0.02), false);
        }
      });
    }

    const maxGenre = Math.max(1, ...genreWeights.values());
    const normalizedGenres = new Map();
    for (const [k, v] of genreWeights.entries()) {
      normalizedGenres.set(k, v / maxGenre);
    }

    const maxTag = Math.max(1, ...tagWeights.values());
    const normalizedTags = new Map();
    for (const [k, v] of tagWeights.entries()) {
      normalizedTags.set(k, v / maxTag);
    }

    const totalScript = Array.from(scriptCounts.values()).reduce((sum, v) => sum + v, 0) || 1;
    const scriptShare = new Map();
    for (const [k, v] of scriptCounts.entries()) {
      scriptShare.set(k, v / totalScript);
    }

    const topArtists = Array.from(artistWeights.values())
      .sort((a, b) => b.weight - a.weight || b.count - a.count);

    const likedArtistsOnly = topArtists.filter(a => a.likedCount > 0);
    const topFavoriteArtists = (likedArtistsOnly.length ? likedArtistsOnly : topArtists)
      .slice()
      .sort((a, b) => (b.likedWeight - a.likedWeight) || (b.likedCount - a.likedCount) || (b.weight - a.weight));

    const topGenres = Array.from(normalizedGenres.entries())
      .sort((a, b) => b[1] - a[1]);

    const topTags = Array.from(normalizedTags.entries())
      .sort((a, b) => b[1] - a[1]);

    return {
      hasLikes: validLikes.length > 0,
      likedTracks: validLikes,
      likedIds,
      likedUserIds,
      likedArtistKeys,
      likedArtistTokens,
      pool,
      artistWeights,
      userIdWeights,
      genreWeights: normalizedGenres,
      tagWeights: normalizedTags,
      titleTokenWeights,
      scriptShare,
      topArtists,
      topFavoriteArtists,
      topGenres,
      topTags
    };
  }

  function isKnownLikedArtist(profile, track) {
    if (!profile || !track) return false;
    const artistKey = waveArtistKey(track);
    if (artistKey && profile.artistWeights?.has(artistKey)) return true;
    if (track.user_id != null && profile.userIdWeights?.has(String(track.user_id))) return true;
    return false;
  }

  function isFavoriteArtistTrack(profile, track) {
    if (!profile || !track) return false;
    if (!profile.hasLikes) return isKnownLikedArtist(profile, track);
    if (track.user_id != null && profile.likedUserIds?.has(String(track.user_id))) return true;
    const artistKey = waveArtistKey(track);
    if (artistKey && profile.likedArtistKeys?.has(artistKey)) return true;
    const token = primaryArtistToken(track);
    if (token && token.length >= 2 && profile.likedArtistTokens?.has(token)) return true;
    return false;
  }

  function getFavoriteArtistEntry(profile, track) {
    if (!profile || !track) return null;
    const artistKey = waveArtistKey(track);
    if (artistKey && profile.artistWeights?.has(artistKey)) {
      return profile.artistWeights.get(artistKey);
    }
    if (track.user_id != null) {
      const uid = String(track.user_id);
      for (const entry of (profile.artistWeights?.values() || [])) {
        if (entry.userId != null && String(entry.userId) === uid) return entry;
      }
    }
    const token = primaryArtistToken(track);
    if (token && token.length >= 2) {
      for (const entry of (profile.artistWeights?.values() || [])) {
        if (primaryArtistToken({ artist: entry.name }) === token) return entry;
      }
    }
    return null;
  }

  function hashString(str) {
    let h = 2166136261;
    const s = String(str || '');
    for (let i = 0; i < s.length; i++) {
      h ^= s.charCodeAt(i);
      h = Math.imul(h, 16777619);
    }
    return h >>> 0;
  }

  function selectTasteSeeds(profile, mood, options = {}) {
    const target = normalizeWaveMood(mood);
    const count = Math.max(1, options.count || 5);
    const cursor = options.cursor || 0;
    const salt = options.salt || 0;
    const recentPlayedIds = options.recentPlayedIds || new Set();
    const recentSeedIds = options.recentSeedIds || new Set();
    const recentSeedArtists = options.recentSeedArtists || new Set();
    const dislikes = options.dislikes || null;
    const queueTracks = Array.isArray(options.queueTracks) ? options.queueTracks : [];
    const isFavorites = target === 'favorites';

    const pool = profile?.pool || [];
    if (!pool.length) return [];

    const rawLikes = Array.isArray(profile?.likedTracks) ? profile.likedTracks : [];
    const fullLikes = rawLikes.filter(t => t && t.id != null && !isAiSlopTrack(t) && !isDislikedTrack(t, dislikes));
    const seedLikes = fullLikes.length
      ? fullLikes
      : rawLikes.filter(t => t && t.id != null && !isAiSlopTrack(t, { allowShort: true }) && !isDislikedTrack(t, dislikes));

    const maxQueueSeeds = isFavorites
      ? (seedLikes.length >= count ? 0 : Math.max(0, options.maxQueueSeeds ?? 0))
      : Math.max(0, options.maxQueueSeeds ?? (queueTracks.length ? 1 : 0));

    const targeted = target === 'energetic' || target === 'calm' || target === 'sad';
    const basePool = isFavorites && seedLikes.length ? seedLikes : pool;
    const compatible = basePool.filter(t => !isDislikedTrack(t, dislikes) && waveMoodFit(t, target) >= 0);
    const matched = targeted ? compatible.filter(t => waveMoodFit(t, target) > 0) : [];
    const preferred = matched.length ? matched : compatible;
    const fullLength = preferred.filter(t => !isAiSlopTrack(t));
    const candidates = fullLength.length ? fullLength : preferred;

    const seedRecencyOrder = new Map();
    let seedPos = 0;
    for (const sid of recentSeedIds) {
      seedRecencyOrder.set(String(sid), seedPos++);
    }

    const total = Math.max(1, candidates.length - 1);
    const scored = candidates.map((track, idx) => {
      const sid = String(track.id);
      const fit = waveMoodFit(track, target);
      const genre = waveGenreKey(track);
      const artist = waveArtistKey(track);
      const artistCount = profile.artistWeights.get(artist)?.count || 0;
      const genreAffinity = profile.genreWeights.get(genre) || 0;
      const recency = target === 'new'
        ? 1.0 - 0.75 * (idx / total)
        : 1.0 - 0.3 * (idx / total);

      // Partition unused seeds strictly before recently-used ones so high mood/affinity scores don't lock seeds
      const usedSeed = recentSeedIds.has(sid);
      const usedArtist = Boolean(artist && recentSeedArtists.has(artist));
      const tier = usedSeed ? 2 : (usedArtist ? 1 : 0);
      const recencyRank = usedSeed ? (seedRecencyOrder.get(sid) ?? 0) : 0;

      let score = recency * 12 + genreAffinity * 8 - (artistCount >= 3 ? Math.min(6, artistCount - 2) : 0);
      if (targeted) {
        score += fit >= 2 ? 32 : fit >= 1 ? 20 : fit > 0 ? 10 : 0;
      }
      if (recentPlayedIds.has(sid)) score -= 6;
      // Rotate broadly across the whole liked library by cursor + session salt
      score += ((hashString(`${sid}:${cursor}:${salt}`) % 53) - 26) * 1.1;
      return { track, score, genre, artist, tier, recencyRank };
    });

    scored.sort((a, b) => a.tier - b.tier || a.recencyRank - b.recencyRank || b.score - a.score);

    const seeds = [];
    const chosenArtists = new Set();
    const chosenGenres = new Map();
    const chosenIds = new Set();

    // Pick compatible queue-tail seeds during wave continuation so the wave surfs forward cleanly
    const queueSeedCandidates = [];
    if (queueTracks.length && maxQueueSeeds > 0) {
      for (let i = queueTracks.length - 1; i >= 0; i--) {
        const qt = queueTracks[i];
        if (!qt || qt.id == null || isAiSlopTrack(qt) || isDislikedTrack(qt, dislikes)) continue;
        const sid = String(qt.id);
        if (!profile.likedIds?.has(sid) && !hasCredibleDiscoveryEngagement(qt, { minPlays: 300, minLikes: 8 })) continue;
        const art = waveArtistKey(qt) || sid;
        if (recentSeedIds.has(sid) || chosenIds.has(sid) || chosenArtists.has(art)) continue;
        const qFit = waveMoodFit(qt, target);
        if (targeted ? qFit <= 0 : qFit < 0) continue;
        queueSeedCandidates.push(qt);
        chosenIds.add(sid);
        chosenArtists.add(art);
        if (queueSeedCandidates.length >= maxQueueSeeds) break;
      }
      chosenIds.clear();
      chosenArtists.clear();
    }

    const maxLikedSeeds = queueSeedCandidates.length
      ? Math.max(1, count - queueSeedCandidates.length)
      : count;

    // First pass: maximize artist AND genre diversity among liked seeds
    for (const item of scored) {
      if (seeds.length >= maxLikedSeeds) break;
      const sid = String(item.track.id);
      const art = item.artist || sid;
      if (chosenIds.has(sid) || chosenArtists.has(art)) continue;
      if (item.genre && (chosenGenres.get(item.genre) || 0) >= 2 && scored.some(other =>
        !chosenIds.has(String(other.track.id)) && !chosenArtists.has(other.artist || String(other.track.id))
        && (!other.genre || (chosenGenres.get(other.genre) || 0) < 2))) {
        continue;
      }
      chosenIds.add(sid);
      chosenArtists.add(art);
      if (item.genre) chosenGenres.set(item.genre, (chosenGenres.get(item.genre) || 0) + 1);
      seeds.push(item.track);
    }

    // Second pass if artist diversity couldn't fill count
    if (seeds.length < maxLikedSeeds) {
      for (const item of scored) {
        if (seeds.length >= maxLikedSeeds) break;
        const sid = String(item.track.id);
        if (chosenIds.has(sid)) continue;
        chosenIds.add(sid);
        seeds.push(item.track);
      }
    }

    // Append current-flow queue seeds
    for (const qt of queueSeedCandidates) {
      if (seeds.length >= count) break;
      const sid = String(qt.id);
      if (chosenIds.has(sid)) continue;
      chosenIds.add(sid);
      seeds.push(qt);
    }

    return seeds;
  }

  function selectFavoriteWaveArtists(profile, options = {}) {
    const count = Math.max(1, options.count || 5);
    const cursor = options.cursor || 0;
    const salt = options.salt || 0;
    const recentFavoriteArtists = options.recentFavoriteArtists || new Set();
    const dislikes = options.dislikes || null;
    const source = Array.isArray(profile?.topFavoriteArtists) && profile.topFavoriteArtists.length
      ? profile.topFavoriteArtists
      : (profile?.topArtists || []);
    if (!source.length) return [];

    const recentOrder = new Map();
    let pos = 0;
    for (const key of recentFavoriteArtists) {
      recentOrder.set(String(key), pos++);
    }

    const scored = [];
    for (const entry of source) {
      if (!entry || (!entry.artistKey && entry.userId == null)) continue;
      const artistKey = entry.artistKey || String(entry.userId);
      if (dislikes?.artistCounts && (dislikes.artistCounts.get(artistKey) || 0) >= 2) continue;
      const token = primaryArtistToken({ artist: entry.name });
      if (dislikes?.artistCounts && token && (dislikes.artistCounts.get(token) || 0) >= 2) continue;

      const used = recentFavoriteArtists.has(artistKey);
      const tier = used ? 1 : 0;
      const recencyRank = used ? (recentOrder.get(artistKey) ?? 0) : 0;
      const lw = entry.likedWeight || entry.weight || 0;
      const lc = entry.likedCount || entry.count || 0;
      const userIdBonus = entry.userId != null ? 4 : 0;
      const jitter = ((hashString(`${artistKey}:${cursor}:${salt}`) % 23) - 11) * 0.9;
      scored.push({
        entry,
        tier,
        recencyRank,
        score: lw * 10 + lc * 6 + userIdBonus + jitter
      });
    }

    scored.sort((a, b) => a.tier - b.tier || a.recencyRank - b.recencyRank || b.score - a.score);
    return scored.slice(0, count).map(item => item.entry);
  }

  function matchesFavoriteArtistEntry(track, artistEntry) {
    if (!track || !artistEntry) return false;
    if (artistEntry.userId != null && track.user_id != null && String(track.user_id) === String(artistEntry.userId)) {
      return true;
    }
    const ak = waveArtistKey(track);
    if (ak && artistEntry.artistKey && ak === artistEntry.artistKey) return true;
    const targetToken = primaryArtistToken({ artist: artistEntry.name });
    const trackToken = primaryArtistToken(track);
    return Boolean(targetToken && targetToken.length >= 2 && trackToken === targetToken);
  }

  function buildTasteSearchQueries(profile, mood, cursor = 0) {
    const target = normalizeWaveMood(mood);
    if (target === 'favorites') return [];

    const genres = (profile?.topGenres || []).map(([g]) => g).filter(Boolean).slice(0, 4);
    const tags = (profile?.topTags || []).map(([t]) => t).filter(Boolean).slice(0, 4);
    const artists = (profile?.topArtists || []).map(a => a.name).filter(Boolean).slice(0, 4);

    const queries = [];
    const pushUnique = q => {
      const clean = String(q || '').trim();
      if (clean && !queries.includes(clean)) queries.push(clean);
    };

    const moodModifiers = {
      energetic: ['remix', 'bass', 'fast', 'club', 'sped up'],
      calm: ['chill', 'ambient', 'lofi', 'acoustic'],
      sad: ['sad', 'melancholy', 'sad acoustic', 'melancholic'],
      new: [String(new Date().getFullYear()), String(new Date().getFullYear() - 1), 'premiere'],
      all: ['']
    }[target] || [''];

    const PURE_MOOD_WORDS = new Set(['sad', 'melancholy', 'calm', 'chill', 'energetic', 'happy', 'fast']);

    if (genres.length || tags.length || artists.length) {
      // Prefer genres actually represented in the user's matching likes.
      const moodGenres = new Map();
      if (['sad', 'calm', 'energetic'].includes(target)) {
        for (const track of profile?.pool || []) {
          const genre = waveGenreKey(track);
          if (genre && matchesWaveMood(track, target)) addWeight(moodGenres, genre, 1);
        }
      }
      const preferred = [...moodGenres].sort((a, b) => b[1] - a[1]).slice(0, 3).map(([g]) => g);
      const styleTerms = [...new Set([...preferred, ...genres, ...tags])]
        .filter(term => !PURE_MOOD_WORDS.has(term))
        .filter(term => {
          if (target === 'sad' || target === 'calm') {
            const energy = energyText(term);
            return !ENERGETIC_HARD_RE.test(energy) && !ENERGETIC_SOFT_RE.test(energy) && !HAPPY_RE.test(term);
          }
          if (target === 'energetic') return !SAD_STRONG_RE.test(term) && !CALM_STRONG_RE.test(term);
          return true;
        });
      styleTerms.forEach((term, idx) => {
        const mod = moodModifiers[(cursor + idx) % moodModifiers.length];
        if (!mod || term.includes(mod) || mod.includes(term)) {
          pushUnique(term);
        } else {
          pushUnique(`${term} ${mod}`);
        }
      });
      if (!queries.length && artists.length && target !== 'sad') {
        artists.forEach((artist, idx) => {
          if (target === 'sad' || target === 'calm' || target === 'energetic') {
            const mod = moodModifiers[(cursor + idx) % moodModifiers.length];
            pushUnique(`${artist} ${mod}`);
          } else {
            pushUnique(artist);
          }
        });
      }
    }

    const ruMoodQueries = {
      energetic: ['бодрая музыка', 'драйв', 'рейв'],
      calm: ['спокойная музыка', 'эмбиент', 'чилл'],
      sad: ['грустный рэп', 'меланхоличный пост панк', 'меланхолия', 'грустная лирика']
    };
    if ((profile?.scriptShare?.get('cyrillic') || 0) >= 0.2 && ruMoodQueries[target]) {
      for (const rq of ruMoodQueries[target]) pushUnique(rq);
    }

    if (!queries.length || target === 'sad' || target === 'calm' || target === 'energetic') {
      const fallback = FALLBACK_MOOD_QUERIES[target] || FALLBACK_MOOD_QUERIES.all;
      for (const fq of fallback) pushUnique(fq);
    }

    // Rotate starting position by cursor so consecutive calls vary queries
    const rotated = [];
    for (let i = 0; i < queries.length; i++) {
      rotated.push(queries[(cursor + i) % queries.length]);
    }
    return rotated.slice(0, 4);
  }

  function trackFreshnessScore(track) {
    if (track?.created_at) {
      const ts = Date.parse(track.created_at);
      if (Number.isFinite(ts)) {
        const ageDays = Math.max(0, (Date.now() - ts) / 86400000);
        if (ageDays <= 30) return 1.0;
        if (ageDays <= 90) return 0.82;
        if (ageDays <= 180) return 0.65;
        if (ageDays <= 365) return 0.45;
        if (ageDays <= 730) return 0.2;
        return -0.25;
      }
    }
    const numericId = Number(track?.id);
    if (Number.isFinite(numericId) && numericId > 0) {
      if (numericId >= 2200000000) return 0.85;
      if (numericId >= 1900000000) return 0.6;
      if (numericId >= 1500000000) return 0.3;
      if (numericId < 900000000) return -0.2;
    }
    return 0;
  }

  // Scarcity can relax popularity and history filters, never the chosen mood.
  function acceptsMoodFit(mood, fit) {
    if (mood === 'sad') return fit >= 1;
    if (mood === 'calm' || mood === 'energetic') return fit > 0;
    return fit >= 0;
  }

  function matchesWaveMood(track, mood) {
    return acceptsMoodFit(mood, waveMoodFit(track, mood));
  }

  function rankWaveCandidates(candidateMap, profile, mood, options = {}) {
    const target = normalizeWaveMood(mood);
    const isFavorites = target === 'favorites';
    const targeted = target === 'energetic' || target === 'calm' || target === 'sad';
    const seenIds = options.seenIds || new Set();
    const recentPlayedIds = options.recentPlayedIds || new Set();
    const recentServedIds = options.recentServedIds || new Set();
    const excludeServed = options.excludeServed !== false;
    const recentSongKeys = options.recentSongKeys || null;
    const seedArtists = options.seedArtists || new Set();
    const cursor = options.cursor || 0;
    const salt = options.salt || 0;
    const allowLiked = Boolean(options.allowLiked);
    const allowLowEngagement = Boolean(options.allowLowEngagement);
    const dislikes = options.dislikes || null;

    const servedOrder = new Map();
    if (!excludeServed && recentServedIds.size) {
      let pos = 0;
      for (const id of recentServedIds) {
        servedOrder.set(String(id), pos++);
      }
    }

    const ranked = [];
    for (const entry of candidateMap.values()) {
      const track = entry?.track;
      if (!track || track.id == null) continue;
      if (isAiSlopTrack(track)) continue;
      if (isDislikedTrack(track, dislikes)) continue;

      const sid = String(track.id);
      if (seenIds.has(sid) || recentPlayedIds.has(sid)) continue;
      if (excludeServed && recentServedIds.has(sid)) continue;
      if ((target === 'new' || !allowLiked) && profile.likedIds.has(sid)) continue;
      if (recentSongKeys && hasMatchingSongKey(track, recentSongKeys)) continue;

      const fit = waveMoodFit(track, target);
      if (!acceptsMoodFit(target, fit)) continue;

      const relatedCount = entry.relatedCount || 0;
      const bestRank = entry.bestRank ?? 25;
      const seedMoodHits = entry.seedMoodHits || 0;
      const artistKey = waveArtistKey(track);
      const artistEntry = artistKey ? profile.artistWeights.get(artistKey) : null;
      const knownLikedArtist = isKnownLikedArtist(profile, track);
      const favArtist = isFavorites ? isFavoriteArtistTrack(profile, track) : false;

      if (!allowLowEngagement && !profile.likedIds.has(sid) && !(isFavorites ? favArtist : knownLikedArtist)) {
        const searchOnly = Boolean(entry.fromSearch && relatedCount === 0);
        const minPlays = isFavorites ? (searchOnly ? 500 : 150) : undefined;
        const minLikes = isFavorites ? (searchOnly ? 10 : 4) : undefined;
        if (!hasCredibleDiscoveryEngagement(track, { fromSearch: searchOnly, minPlays, minLikes })) continue;
        if (track.duration_ms && track.duration_ms > 15 * 60 * 1000) continue;
      }

      let score = 0;
      if (isFavorites) {
        // Favorites wave values (1) high-confidence similarity to liked seeds and (2) favorite artists' unliked tracks
        if (relatedCount > 0) {
          score += Math.max(8, 28 - bestRank * 0.75);
          if (relatedCount > 1) {
            score += Math.min(24, 12 * (relatedCount - 1));
          }
        }
        if (entry.fromHop) {
          score += 4;
        }
        if (favArtist) {
          const favEntry = getFavoriteArtistEntry(profile, track) || artistEntry;
          const lw = favEntry?.likedWeight ?? favEntry?.weight ?? 1;
          const lc = favEntry?.likedCount ?? favEntry?.count ?? 1;
          score += 18 + Math.min(24, lw * 4.5 + lc * 3.5);
          if (entry.fromArtistCatalog) {
            score += Math.max(2, 14 - (entry.bestCatalogRank ?? 20) * 0.6);
          }
        } else if (relatedCount === 0) {
          score -= 18;
        } else {
          score += 8;
        }
      } else {
        // 1. Collaborative similarity evidence from SoundCloud /related (capped so cluster hubs don't monopolize every wave)
        if (relatedCount > 0) {
          score += Math.max(4, 22 - bestRank * 0.6);
          if (relatedCount > 1) {
            score += Math.min(16, 8 * (relatedCount - 1));
          }
        }
        if (entry.fromHop && !knownLikedArtist) {
          score += cursor > 0 ? 9 : 4;
        }

        // 2. Prioritize NEW similar artists instead of fixating on artists already in likes
        if (!knownLikedArtist) {
          score += relatedCount > 0 ? 18 : 6;
        } else if (seedArtists.has(artistKey) || (artistEntry?.count || 0) >= 2) {
          score -= 12;
        } else {
          score -= 4;
        }

        // 3. Search-only / artist-catalog tracks rank well when relevant
        if (entry.fromSearch && relatedCount === 0) {
          score -= 4;
        }
      }

      // 4. User style alignment (genres, tags, title tokens, script, duration/beat-spam guard)
      const genre = waveGenreKey(track);
      const genreWeight = genre ? (profile.genreWeights.get(genre) || 0) : 0;
      if (genreWeight > 0) {
        score += 22 * genreWeight;
      }

      let tagMatch = 0;
      for (const tag of parseTrackTags(track.tag_list)) {
        tagMatch += profile.tagWeights.get(tag) || 0;
      }
      score += Math.min(18, tagMatch * 12);

      if (genreWeight > 0 && tagMatch > 0) {
        score += 6;
      } else if (genre && genreWeight === 0 && tagMatch === 0 && (profile.topGenres?.length || 0) >= 2 && relatedCount < 2) {
        score -= 8;
      }

      let tokenMatch = 0;
      for (const token of extractTitleTokens(track)) {
        tokenMatch += profile.titleTokenWeights.get(token) || 0;
      }
      score += Math.min(10, tokenMatch * 3);

      const script = detectScriptBucket(track);
      if (script) {
        const share = profile.scriptShare.get(script) || 0;
        if (share > 0) {
          score += 10 * share;
        }
        if (script === 'cjk' && share < 0.05) {
          score -= 10;
        } else if (share === 0 && Math.max(0, ...profile.scriptShare.values()) >= 0.75) {
          score -= 6;
        }
      }

      if (!profile.likedIds.has(sid) && track.duration_ms && track.duration_ms > 8 * 60 * 1000) {
        score -= 20;
      }
      if (!profile.likedIds.has(sid) && /\b(?:type\s+beat|free\s+beat|free\s+for\s+profit)\b/i.test(String(track.title || ''))) {
        score -= 28;
      }

      // 5. Section / Mood alignment
      if (targeted) {
        if (fit >= 2) score += 36;
        else if (fit >= 1) score += 22;
        else if (fit > 0) score += 10;
        else if (seedMoodHits > 0) score += 6;
        else score -= 12;
      }

      // 6. Freshness boost (only for tracks with real engagement so fresh AI slop isn't boosted)
      const plays = Number(track.playback_count || 0);
      const likes = Number(track.likes_count || 0);
      const freshness = trackFreshnessScore(track);
      const hasRealTraction = !hasEngagementStats(track) || plays >= 500 || likes >= 15;
      if (hasRealTraction) {
        if (target === 'new') {
          score += freshness * 32;
        } else {
          score += freshness * 4;
        }
      } else if (freshness > 0) {
        score -= 10;
      }

      // 7. Gentle engagement tiebreaker (helps genuine tracks beat zero-play spam)
      if (plays > 0 || likes > 0) {
        score += Math.min(4, Math.log10(1 + plays + likes * 10) * 0.7);
      }

      // 8. Penalize tracks already shown in earlier feeds if relaxing served exclusion
      if (!excludeServed && recentServedIds.has(sid)) {
        const idx = servedOrder.get(sid) || 0;
        score -= 50 + (idx / Math.max(1, recentServedIds.size)) * 20;
      }

      // 9. Penalize tracks from artists or tags with prior dislikes
      const artistDislikes = getArtistDislikeCount(track, dislikes);
      if (artistDislikes > 0) {
        score -= artistDislikes * 35;
      }
      if (dislikes && dislikes.tagCounts && dislikes.tagCounts.size) {
        let tagDislikeHits = 0;
        for (const tag of parseTrackTags(track.tag_list)) {
          tagDislikeHits += dislikes.tagCounts.get(tag) || 0;
        }
        if (tagDislikeHits > 0) {
          score -= Math.min(12, tagDislikeHits * 2);
        }
      }

      // 10. Meaningful deterministic variation by cursor + salt so refreshes & sessions explore varied candidates
      score += ((hashString(`${sid}:${cursor}:${salt}`) % 29) - 14) * 0.9;

      ranked.push({ track, score, fit });
    }

    ranked.sort((a, b) => b.score - a.score);

    // Deduplicate same-song reuploads/edits (slowed/sped up/loop), keeping the highest-scoring copy
    const deduped = [];
    const seenSongs = new Set();
    for (const item of ranked) {
      if (hasMatchingSongKey(item.track, seenSongs)) continue;
      addTrackSongKeys(item.track, seenSongs);
      deduped.push(item.track);
    }
    return deduped;
  }

  function orderWaveRecommendations(tracks, limit, precedingTrack, mixMoods = false, maxPerArtist = 2, options = {}) {
    const artistCounts = new Map();
    let previousArtists = new Set(waveEffectiveArtists(precedingTrack));
    for (const art of previousArtists) {
      artistCounts.set(art, 1);
    }
    let previousMood = mixMoods ? waveTrackMood(precedingTrack) : '';

    const cursor = options.cursor || 0;
    const salt = options.salt || 0;
    const diversifyWindow = Math.max(1, options.diversifyWindow || 1);
    const seenSongs = new Set(options.recentSongKeys || []);

    const remaining = [];
    for (const track of (Array.isArray(tracks) ? tracks : [])) {
      if (!track) continue;
      if (hasMatchingSongKey(track, seenSongs)) continue;
      addTrackSongKeys(track, seenSongs);
      remaining.push({
        track,
        rank: remaining.length,
        artists: waveEffectiveArtists(track),
        mood: mixMoods ? waveTrackMood(track) : ''
      });
    }

    const ordered = [];
    while (remaining.length && ordered.length < limit) {
      const underCap = remaining.filter(({ artists }) =>
        !artists.length || artists.every(art => (artistCounts.get(art) || 0) < maxPerArtist));
      const pool = underCap.length ? underCap : remaining;

      const hasAlternative = pool.some(({ artists }) =>
        artists.length && artists.every(art => !previousArtists.has(art)));
      const hasNewArtist = ordered.length < 5 && pool.some(({ artists }) =>
        artists.length && artists.every(art => !artistCounts.has(art)));

      const eligible = [];
      for (const item of pool) {
        const { rank, artists, mood } = item;
        if (hasNewArtist && (!artists.length || artists.some(art => artistCounts.has(art)))) continue;
        if (hasAlternative && artists.some(art => previousArtists.has(art))) continue;
        const maxCount = artists.reduce((m, art) => Math.max(m, artistCounts.get(art) || 0), 0);
        const repeatMood = mood && mood === previousMood ? 6 : 0;
        const score = rank + 6 * maxCount + repeatMood;
        eligible.push({ item, score });
      }

      eligible.sort((a, b) => a.score - b.score);
      const pickPool = eligible.slice(0, Math.min(diversifyWindow, eligible.length));
      const pickedIdx = pickPool.length > 1
        ? hashString(`${pickPool[0].item.track.id}:${cursor}:${salt}:${ordered.length}`) % pickPool.length
        : 0;
      const bestPoolItem = (pickPool[pickedIdx] || eligible[0] || { item: pool[0] }).item;

      const removeIdx = remaining.indexOf(bestPoolItem);
      const [{ track, artists, mood }] = remaining.splice(removeIdx >= 0 ? removeIdx : 0, 1);
      ordered.push(track);
      for (const art of artists) {
        artistCounts.set(art, (artistCounts.get(art) || 0) + 1);
      }
      previousArtists = new Set(artists);
      previousMood = mood;
    }

    return ordered;
  }

  function selectFavoriteWaveTracks(profile, limit, options = {}) {
    const seenIds = options.seenIds || new Set();
    const excludeIds = options.excludeIds || new Set();
    const recentPlayedIds = options.recentPlayedIds || new Set();
    const recentServedIds = options.recentServedIds || new Set();
    const recentSongKeys = options.recentSongKeys || null;
    const cursor = options.cursor || 0;
    const salt = options.salt || 0;
    const precedingTrack = options.precedingTrack || null;
    const isReplenish = Boolean(options.isReplenish);
    const allowCycle = options.allowCycle !== undefined ? Boolean(options.allowCycle) : !isReplenish;

    const rawLiked = (profile?.likedTracks || []).filter(track =>
      !excludeIds.has(String(track?.id)) && !isDislikedTrack(track, options.dislikes));
    const fullLiked = rawLiked.filter(t => t && t.id != null && !isAiSlopTrack(t));
    const liked = fullLiked.length ? fullLiked : rawLiked.filter(t => t && t.id != null && !isAiSlopTrack(t, { allowShort: true }));
    if (!liked.length) return [];

    let candidates = liked.filter(t => {
      const sid = String(t.id);
      return !seenIds.has(sid) && !excludeIds.has(sid) && !recentPlayedIds.has(sid) && !recentServedIds.has(sid);
    });
    if (candidates.length < Math.min(limit, liked.length)) {
      const freshUnplayed = liked.filter(t => {
        const sid = String(t.id);
        return !seenIds.has(sid) && !excludeIds.has(sid) && !recentPlayedIds.has(sid);
      });
      if (freshUnplayed.length >= Math.min(limit, liked.length)) {
        candidates = freshUnplayed;
      } else {
        const freshNoExclude = liked.filter(t => !seenIds.has(String(t.id)) && !excludeIds.has(String(t.id)));
        if (freshNoExclude.length >= Math.min(limit, liked.length)) {
          candidates = freshNoExclude;
        } else {
          const notInQueue = liked.filter(t => !seenIds.has(String(t.id)));
          if (notInQueue.length) {
            candidates = notInQueue;
          } else if (allowCycle) {
            candidates = liked.filter(t => !excludeIds.has(String(t.id)));
            if (!candidates.length) candidates = liked;
          } else {
            return [];
          }
        }
      }
    }

    const total = Math.max(1, candidates.length - 1);
    const scored = candidates.map((track, idx) => {
      const sid = String(track.id);
      const recency = 1.0 - 0.35 * (idx / total);
      const servedPenalty = recentServedIds.has(sid) ? -14 : 0;
      const playedPenalty = recentPlayedIds.has(sid) ? -20 : 0;
      const jitter = ((hashString(`${sid}:${cursor}:${salt}`) % 37) - 18) * 0.9;
      return { track, score: recency * 12 + servedPenalty + playedPenalty + jitter };
    });

    scored.sort((a, b) => b.score - a.score);
    const tracks = scored.map(item => item.track);
    const orderOptions = { cursor, salt, diversifyWindow: 3 };
    const fresh = orderWaveRecommendations(tracks, limit, precedingTrack, true, 1, {
      ...orderOptions, recentSongKeys
    });
    if (fresh.length || !allowCycle) return fresh;

    // Once all favorites have been heard, prefer a different song at the cycle boundary.
    const lastSongKeys = collectSongKeys([precedingTrack]);
    const alternatives = tracks.filter(track => String(track.id) !== String(precedingTrack?.id)
      && !hasMatchingSongKey(track, lastSongKeys));
    return orderWaveRecommendations(alternatives.length ? alternatives : tracks,
      limit, precedingTrack, true, 1, orderOptions);
  }

  function filterDiverseDiscoveries(discoveries, profile, limit) {
    const freshCount = discoveries.filter(track => !isKnownLikedArtist(profile, track)).length;
    const knownLimit = Math.max(Math.ceil(limit / 3), limit - freshCount);
    let knownCount = 0;
    return discoveries.filter(track => {
      if (!isKnownLikedArtist(profile, track)) return true;
      return ++knownCount <= knownLimit;
    });
  }

  function composeFavoriteWaveQueue(discoveries, profile, limit = 18, options = {}) {
    const seenIds = options.seenIds || new Set();
    const excludeIds = options.excludeIds || new Set();
    const recentPlayedIds = options.recentPlayedIds || new Set();
    const recentServedIds = options.recentServedIds || new Set();
    const recentSongKeys = options.recentSongKeys || null;
    const precedingTrack = options.precedingTrack || null;
    const cursor = options.cursor || 0;
    const salt = options.salt || 0;
    const isReplenish = Boolean(options.isReplenish);
    const allowCycle = options.allowCycle !== undefined ? Boolean(options.allowCycle) : !isReplenish;
    const dislikes = options.dislikes || null;

    const likedIds = profile?.likedIds || new Set();
    const likedSongKeys = collectSongKeys(profile?.likedTracks);
    const blockedIds = new Set();
    for (const id of seenIds) blockedIds.add(String(id));
    for (const id of excludeIds) blockedIds.add(String(id));
    for (const id of recentPlayedIds) blockedIds.add(String(id));

    const discoverySongs = new Set([...(recentSongKeys || []), ...likedSongKeys]);
    const seenDiscIds = new Set();
    const artistFresh = [];
    const artistServed = [];
    const similarFresh = [];
    const similarServed = [];

    for (const track of (Array.isArray(discoveries) ? discoveries : [])) {
      if (!track || track.id == null || isAiSlopTrack(track) || isDislikedTrack(track, dislikes)) continue;
      const sid = String(track.id);
      if (blockedIds.has(sid) || likedIds.has(sid) || seenDiscIds.has(sid)) continue;
      if (hasMatchingSongKey(track, discoverySongs)) continue;
      seenDiscIds.add(sid);
      addTrackSongKeys(track, discoverySongs);
      const bucketTarget = isFavoriteArtistTrack(profile, track)
        ? (recentServedIds.has(sid) ? artistServed : artistFresh)
        : (recentServedIds.has(sid) ? similarServed : similarFresh);
      bucketTarget.push(track);
    }

    const artistTracks = [...artistFresh, ...artistServed];
    const similarTracks = [...similarFresh, ...similarServed];

    const likedPool = selectFavoriteWaveTracks(profile, limit, {
      seenIds,
      excludeIds,
      recentPlayedIds,
      recentServedIds,
      recentSongKeys,
      cursor,
      salt,
      precedingTrack,
      isReplenish,
      allowCycle: false,
      dislikes
    });

    if (allowCycle) {
      const neededForStart = !isReplenish && likedPool.length < Math.max(2, Math.round(limit * 0.35));
      const neededForFill = (likedPool.length + artistTracks.length + similarTracks.length) < limit;
      if (neededForStart || neededForFill) {
        const extraLiked = selectFavoriteWaveTracks(profile, limit, {
          seenIds,
          excludeIds,
          recentPlayedIds,
          recentServedIds,
          recentSongKeys,
          cursor,
          salt,
          precedingTrack,
          isReplenish,
          allowCycle: true,
          dislikes
        });
        const addedLikedIds = new Set(likedPool.map(t => String(t.id)));
        for (const t of extraLiked) {
          const sid = String(t.id);
          if (addedLikedIds.has(sid)) continue;
          if (isReplenish && !neededForFill && seenIds.has(sid)) continue;
          likedPool.push(t);
          addedLikedIds.add(sid);
        }
      }
    }

    const totalAvailable = likedPool.length + artistTracks.length + similarTracks.length;
    if (!totalAvailable) return [];

    const targetCount = Math.min(limit, totalAvailable);
    const baseLiked = Math.round(targetCount * 0.38);
    const baseArtist = Math.round(targetCount * 0.34);
    const baseSimilar = Math.max(0, targetCount - baseLiked - baseArtist);

    const quotas = {
      liked: Math.min(likedPool.length, baseLiked),
      artist: Math.min(artistTracks.length, baseArtist),
      similar: Math.min(similarTracks.length, baseSimilar)
    };

    let remainingQuota = targetCount - (quotas.liked + quotas.artist + quotas.similar);
    const avail = {
      liked: likedPool.length,
      artist: artistTracks.length,
      similar: similarTracks.length
    };
    const fillOrder = ['artist', 'similar', 'liked'];
    while (remainingQuota > 0) {
      let progressed = false;
      for (const key of fillOrder) {
        if (remainingQuota <= 0) break;
        if (quotas[key] < avail[key]) {
          quotas[key] += 1;
          remainingQuota -= 1;
          progressed = true;
        }
      }
      if (!progressed) break;
    }

    const pools = {
      liked: [...likedPool],
      artist: [...artistTracks],
      similar: [...similarTracks]
    };
    const pickedCounts = { liked: 0, artist: 0, similar: 0 };
    const artistCounts = new Map();
    let previousArtists = new Set(waveEffectiveArtists(precedingTrack));
    for (const art of previousArtists) {
      artistCounts.set(art, 1);
    }
    const usedSongKeys = new Set(recentSongKeys || []);
    const pickedIds = new Set();
    const maxPerArtist = 2;

    const takeFromBucket = (bucketKey, allowRepeatArtist) => {
      const list = pools[bucketKey];
      if (!list || !list.length) return null;

      // Drop entries already picked or sharing a song key
      for (let i = list.length - 1; i >= 0; i--) {
        const item = list[i];
        const sid = String(item?.id ?? '');
        if (!sid || pickedIds.has(sid) || hasMatchingSongKey(item, usedSongKeys)) {
          list.splice(i, 1);
        }
      }
      if (!list.length) return null;

      let chosenIdx = list.findIndex(item => {
        const arts = waveEffectiveArtists(item);
        if (arts.some(a => previousArtists.has(a))) return false;
        return !arts.length || arts.every(a => (artistCounts.get(a) || 0) < maxPerArtist);
      });

      if (chosenIdx < 0) {
        chosenIdx = list.findIndex(item => !waveEffectiveArtists(item).some(a => previousArtists.has(a)));
      }

      if (chosenIdx < 0 && allowRepeatArtist) {
        chosenIdx = list.findIndex(item => {
          const arts = waveEffectiveArtists(item);
          return !arts.length || arts.every(a => (artistCounts.get(a) || 0) < maxPerArtist);
        });
        if (chosenIdx < 0) chosenIdx = 0;
      }

      if (chosenIdx < 0) return null;
      const [picked] = list.splice(chosenIdx, 1);
      return picked;
    };

    const schedule = ['liked', 'artist', 'similar'];
    const ordered = [];
    let step = 0;
    while (ordered.length < targetCount) {
      const hasAnyUnderQuota = schedule.some(b => pools[b].length > 0 && pickedCounts[b] < quotas[b]);
      const eligibleBuckets = [];
      for (let offset = 0; offset < schedule.length; offset++) {
        const b = schedule[(step + offset) % schedule.length];
        if (!pools[b].length) continue;
        if (hasAnyUnderQuota && pickedCounts[b] >= quotas[b]) continue;
        eligibleBuckets.push(b);
      }
      if (!eligibleBuckets.length) break;

      let picked = null;
      let chosenBucket = null;
      for (const b of eligibleBuckets) {
        picked = takeFromBucket(b, false);
        if (picked) {
          chosenBucket = b;
          break;
        }
      }
      if (!picked) {
        for (const b of eligibleBuckets) {
          picked = takeFromBucket(b, true);
          if (picked) {
            chosenBucket = b;
            break;
          }
        }
      }
      if (!picked) break;

      ordered.push(picked);
      pickedCounts[chosenBucket] += 1;
      pickedIds.add(String(picked.id));
      addTrackSongKeys(picked, usedSongKeys);
      const arts = waveEffectiveArtists(picked);
      for (const art of arts) {
        artistCounts.set(art, (artistCounts.get(art) || 0) + 1);
      }
      previousArtists = new Set(arts);
      step += 1;
    }

    return ordered;
  }

  function blendDiscoveryWithFavorites(discoveries, profile, mood, limit, options = {}) {
    const target = normalizeWaveMood(mood);
    if (target === 'favorites') {
      return composeFavoriteWaveQueue(discoveries, profile, limit, options);
    }
    const seenIds = options.seenIds || new Set();
    const recentPlayedIds = options.recentPlayedIds || new Set();
    const recentServedIds = options.recentServedIds || new Set();
    const recentSongKeys = options.recentSongKeys || null;
    const precedingTrack = options.precedingTrack || null;
    const cursor = options.cursor || 0;
    const salt = options.salt || 0;
    const dislikes = options.dislikes || null;

    const likedSongKeys = collectSongKeys(profile?.likedTracks);
    const unavailableSongs = new Set([...(recentSongKeys || []), ...likedSongKeys]);
    const candidateIds = new Set();
    const cleanDiscoveries = filterDiverseDiscoveries(
      (Array.isArray(discoveries) ? discoveries : []).filter(track => {
        if (track?.id == null || isDislikedTrack(track, dislikes)) return false;
        if (!matchesWaveMood(track, target)) return false;
        const id = String(track.id);
        if (seenIds.has(id) || recentPlayedIds.has(id) || profile?.likedIds?.has(id)
          || candidateIds.has(id) || hasMatchingSongKey(track, unavailableSongs)) return false;
        candidateIds.add(id);
        addTrackSongKeys(track, unavailableSongs);
        return true;
      }),
      profile,
      limit
    );
    const orderedDiscoveries = orderWaveRecommendations(cleanDiscoveries, limit, precedingTrack, target === 'all', 1, {
      cursor, salt, diversifyWindow: 3, recentSongKeys
    });

    if (target !== 'all' || orderedDiscoveries.length < 6 || limit <= 6) return orderedDiscoveries;

    const favorite = (profile?.likedTracks || [])
      .filter(track => {
        if (track?.id == null || isAiSlopTrack(track) || isDislikedTrack(track, dislikes)) return false;
        const id = String(track.id);
        return !seenIds.has(id) && !recentPlayedIds.has(id) && !recentServedIds.has(id)
          && !hasMatchingSongKey(track, recentSongKeys);
      })
      .sort((a, b) => (hashString(`${a.id}:${cursor}:${salt}`) % 23) - (hashString(`${b.id}:${cursor}:${salt}`) % 23))[0];

    if (!favorite) return orderedDiscoveries;
    return [...orderedDiscoveries.slice(0, 6), favorite, ...orderedDiscoveries.slice(6, limit - 1)];
  }

  async function invokeRelatedTracks(api, trackId) {
    if (!api || trackId == null) return [];
    try {
      const res = typeof api.getRelatedTracks === 'function'
        ? await api.getRelatedTracks(trackId)
        : (typeof api.invoke === 'function' ? await api.invoke('get_related_tracks', { trackId }) : []);
      return Array.isArray(res) ? res : [];
    } catch (_) {
      return [];
    }
  }

  async function invokeArtistTracks(api, userId, limit = 30) {
    if (!api || userId == null) return [];
    try {
      const res = typeof api.getArtistTracks === 'function'
        ? await api.getArtistTracks(userId, limit)
        : (typeof api.invoke === 'function' ? await api.invoke('get_artist_tracks', { userId, limit }) : []);
      return Array.isArray(res) ? res : [];
    } catch (_) {
      return [];
    }
  }

  async function invokeSoundCloudSearch(api, query, offset = 0) {
    if (!api || !query) return [];
    try {
      const res = typeof api.searchTracks === 'function'
        ? await api.searchTracks(query, 'soundcloud', offset)
        : (typeof api.invoke === 'function'
          ? await api.invoke('search_tracks', offset ? { query, provider: 'soundcloud', offset } : { query, provider: 'soundcloud' })
          : []);
      return Array.isArray(res) ? res : [];
    } catch (_) {
      return [];
    }
  }

  function trimOrderedSet(set, maxSize) {
    while (set.size > maxSize) {
      const oldest = set.values().next().value;
      set.delete(oldest);
    }
  }

  function pushOrderedSet(set, value, maxSize) {
    if (value == null) return;
    const key = String(value);
    if (!key) return;
    set.delete(key);
    set.add(key);
    trimOrderedSet(set, maxSize);
  }

  function createWaveCache(ttlMs = 15 * 60 * 1000) {
    const related = new Map();
    const artistTracks = new Map();
    const searchOffsets = new Map();
    const recentSeedIds = new Set();
    const recentSeedArtists = new Set();
    const recentFavoriteArtists = new Set();
    const recentHopIds = new Set();
    const maxSeedHistory = 80;
    const maxArtistHistory = 40;
    const maxHopHistory = 120;

    const getCached = async (store, key, fetcher) => {
      const k = String(key);
      const hit = store.get(k);
      if (hit && Date.now() - hit.at < ttlMs) {
        return hit.data;
      }
      const data = await fetcher();
      if (Array.isArray(data) && data.length > 0) {
        store.set(k, { data, at: Date.now() });
        if (store.size > 40) {
          const oldestKey = store.keys().next().value;
          store.delete(oldestKey);
        }
      }
      return Array.isArray(data) ? data : [];
    };

    return {
      recentSeedIds,
      recentSeedArtists,
      recentFavoriteArtists,
      recentHopIds,
      hydrate(state = {}) {
        for (const id of (Array.isArray(state.seedIds) ? state.seedIds : [])) {
          pushOrderedSet(recentSeedIds, id, maxSeedHistory);
        }
        for (const art of (Array.isArray(state.seedArtists) ? state.seedArtists : [])) {
          pushOrderedSet(recentSeedArtists, art, maxArtistHistory);
        }
        for (const art of (Array.isArray(state.favoriteArtists) ? state.favoriteArtists : [])) {
          pushOrderedSet(recentFavoriteArtists, art, maxArtistHistory);
        }
        for (const id of (Array.isArray(state.hopIds) ? state.hopIds : [])) {
          pushOrderedSet(recentHopIds, id, maxHopHistory);
        }
      },
      exportState() {
        return {
          seedIds: Array.from(recentSeedIds),
          seedArtists: Array.from(recentSeedArtists),
          favoriteArtists: Array.from(recentFavoriteArtists),
          hopIds: Array.from(recentHopIds)
        };
      },
      pruneExpired() {
        const now = Date.now();
        for (const store of [related, artistTracks]) {
          for (const [k, v] of store.entries()) {
            if (!v || now - v.at >= ttlMs) store.delete(k);
          }
          while (store.size > 20) {
            const oldestKey = store.keys().next().value;
            if (oldestKey === undefined) break;
            store.delete(oldestKey);
          }
        }
      },
      rememberSeeds(seeds) {
        for (const s of seeds || []) {
          if (!s || s.id == null) continue;
          pushOrderedSet(recentSeedIds, s.id, maxSeedHistory);
          const art = waveArtistKey(s);
          if (art) pushOrderedSet(recentSeedArtists, art, maxArtistHistory);
        }
      },
      rememberFavoriteArtists(artists) {
        for (const a of artists || []) {
          const key = a?.artistKey || (a?.userId != null ? String(a.userId) : '');
          if (key) pushOrderedSet(recentFavoriteArtists, key, maxArtistHistory);
        }
      },
      rememberHops(hops) {
        for (const h of hops || []) {
          if (!h || h.id == null) continue;
          pushOrderedSet(recentHopIds, h.id, maxHopHistory);
        }
      },
      nextSearchOffset(query, stride = 20, maxOffset = 80) {
        const key = String(query || '').trim().toLowerCase();
        if (!key) return 0;
        const current = searchOffsets.get(key) || 0;
        searchOffsets.set(key, (current + stride) > maxOffset ? 0 : current + stride);
        return current;
      },
      getRelated(trackId, api) {
        return getCached(related, trackId, () => invokeRelatedTracks(api, trackId));
      },
      getArtistTracks(userId, api, limit = 30) {
        return getCached(artistTracks, userId, () => invokeArtistTracks(api, userId, limit));
      },
      getRelatedSources(seedIds) {
        const sources = [];
        const now = Date.now();
        for (const [id, entry] of related) {
          if (seedIds.has(id) && now - entry.at < ttlMs) {
            sources.push({ key: `rel:${id}`, list: entry.data, isRelated: true });
          }
        }
        return sources;
      },
      getCachedArtistSources(userIds) {
        const sources = [];
        const now = Date.now();
        for (const [id, entry] of artistTracks) {
          if ((!userIds || userIds.has(String(id))) && now - entry.at < ttlMs) {
            sources.push({ key: `favart:${id}`, list: entry.data, isRelated: false, fromArtistCatalog: true });
          }
        }
        return sources;
      },
      clear() {
        related.clear();
        artistTracks.clear();
        searchOffsets.clear();
        recentSeedIds.clear();
        recentSeedArtists.clear();
        recentFavoriteArtists.clear();
        recentHopIds.clear();
      }
    };
  }

  function recordCandidate(candidateMap, track, meta) {
    if (!track || track.id == null || isAiSlopTrack(track)) return;
    const sid = String(track.id);
    let entry = candidateMap.get(sid);
    if (!entry) {
      entry = {
        track,
        sources: new Set(),
        relatedCount: 0,
        bestRank: 99,
        bestCatalogRank: 99,
        seedMoodHits: 0,
        fromHop: false,
        fromArtistCatalog: false,
        fromSearch: false
      };
      candidateMap.set(sid, entry);
    }
    if (meta.sourceKey && !entry.sources.has(meta.sourceKey)) {
      entry.sources.add(meta.sourceKey);
      if (meta.isRelated) {
        entry.relatedCount += 1;
        if (meta.seedFit > 0) entry.seedMoodHits += 1;
      }
    }
    if (meta.isRelated && typeof meta.rank === 'number' && meta.rank < entry.bestRank) {
      entry.bestRank = meta.rank;
    }
    if (meta.fromArtistCatalog && typeof meta.rank === 'number' && meta.rank < entry.bestCatalogRank) {
      entry.bestCatalogRank = meta.rank;
    }
    if (meta.fromHop) entry.fromHop = true;
    if (meta.fromArtistCatalog) entry.fromArtistCatalog = true;
    if (meta.fromSearch) entry.fromSearch = true;
  }

  function raceWithTimeout(tasks, timeoutMs) {
    if (!tasks.length) return Promise.resolve();
    let timer;
    return Promise.race([
      Promise.allSettled(tasks),
      new Promise(resolve => { timer = setTimeout(resolve, timeoutMs); })
    ]).finally(() => clearTimeout(timer));
  }

  async function fetchFavoriteArtistCandidates(artistEntry, waveCache, api, candidateMap) {
    if (!artistEntry) return;
    let list = [];
    let fromSearch = false;
    if (artistEntry.userId != null) {
      list = await waveCache.getArtistTracks(artistEntry.userId, api, 30);
    }
    if (!list.length && artistEntry.name) {
      const offset = waveCache.nextSearchOffset(`artist:${artistEntry.artistKey || artistEntry.name}`, 20, 40);
      const rawSearch = await invokeSoundCloudSearch(api, artistEntry.name, offset);
      list = rawSearch.filter(t => matchesFavoriteArtistEntry(t, artistEntry));
      fromSearch = true;
    }
    const sourceTag = artistEntry.userId != null ? artistEntry.userId : artistEntry.artistKey;
    list.slice(0, 25).forEach((track, rank) => {
      recordCandidate(candidateMap, track, {
        sourceKey: `favart:${sourceTag}`,
        isRelated: false,
        rank,
        fromArtistCatalog: true,
        fromSearch
      });
    });
  }

  async function collectWaveCandidates({
    profile,
    mood,
    cursor = 0,
    salt = 0,
    api,
    cache,
    seenIds = new Set(),
    recentPlayedIds = new Set(),
    recentServedIds = new Set(),
    recentSongKeys = null,
    queueTracks = [],
    isReplenish = false,
    maxQueueSeeds,
    dislikes = null,
    refreshSongKeys = null,
    timeoutMs = 3200
  }) {
    const target = normalizeWaveMood(mood);
    const isFavorites = target === 'favorites';
    const targeted = target === 'energetic' || target === 'calm' || target === 'sad';
    const waveCache = cache || createWaveCache();
    const seeds = selectTasteSeeds(profile, target, {
      cursor,
      salt,
      count: 5,
      recentPlayedIds,
      recentSeedIds: waveCache.recentSeedIds,
      recentSeedArtists: waveCache.recentSeedArtists,
      dislikes,
      queueTracks,
      maxQueueSeeds: maxQueueSeeds ?? (isReplenish ? 2 : 1)
    });
    waveCache.rememberSeeds(seeds);

    const favArtists = isFavorites
      ? selectFavoriteWaveArtists(profile, {
          count: 5,
          cursor,
          salt,
          recentFavoriteArtists: waveCache.recentFavoriteArtists,
          dislikes
        })
      : [];
    if (favArtists.length) {
      waveCache.rememberFavoriteArtists(favArtists);
    }

    const candidateMap = new Map();
    const seedIds = new Set(seeds.map(s => String(s.id)));
    const seedArtists = new Set(seeds.map(waveArtistKey).filter(Boolean));
    const likedSongKeys = collectSongKeys(profile?.likedTracks);
    const blockedSongKeys = new Set(recentSongKeys || []);
    for (const k of likedSongKeys) blockedSongKeys.add(k);

    // 1. Primary wave discovery: parallel SoundCloud /related across diverse taste seeds,
    // plus favorite artists' catalogs when in Favorites mode or targeted search when needed.
    const moodSeedCount = targeted ? seeds.filter(s => waveMoodFit(s, target) >= 1).length : seeds.length;
    const primaryQueryLimit = isFavorites ? 0 : (seeds.length === 0 || (targeted && moodSeedCount < 3) ? 2 : 0);
    const primaryQueries = primaryQueryLimit > 0
      ? buildTasteSearchQueries(profile, target, cursor).slice(0, primaryQueryLimit)
      : [];

    const primaryTasks = [
      ...seeds.map(seed => (async () => {
        const seedFit = waveMoodFit(seed, target);
        const list = await waveCache.getRelated(seed.id, api);
        list.slice(0, 50).forEach((track, rank) => {
          recordCandidate(candidateMap, track, {
            sourceKey: `rel:${seed.id}`,
            isRelated: true,
            rank,
            seedFit
          });
        });
      })()),
      ...favArtists.map(artistEntry => fetchFavoriteArtistCandidates(artistEntry, waveCache, api, candidateMap)),
      ...primaryQueries.map(q => (async () => {
        const offset = waveCache.nextSearchOffset(q);
        const list = await invokeSoundCloudSearch(api, q, offset);
        list.slice(0, 30).forEach((track, rank) => {
          recordCandidate(candidateMap, track, {
            sourceKey: `q:${q}:${offset}`,
            isRelated: false,
            rank,
            fromSearch: true
          });
        });
      })())
    ];

    const deadline = Date.now() + timeoutMs;
    await raceWithTimeout(primaryTasks, refreshSongKeys ? Math.min(2200, timeoutMs) : timeoutMs);

    const rankOpts = {
      seenIds,
      recentPlayedIds,
      recentServedIds,
      excludeServed: true,
      recentSongKeys: blockedSongKeys,
      seedArtists,
      cursor,
      salt,
      allowLiked: false,
      dislikes
    };

    let ranked = rankWaveCandidates(candidateMap, profile, target, rankOpts);

    // 2. Branch outward via 2nd-hop /related through UNFAMILIAR tracks, extra artist catalogs & paginated search
    const favArtistMatchCount = isFavorites ? ranked.filter(t => isFavoriteArtistTrack(profile, t)).length : 0;
    const similarMatchCount = isFavorites ? (ranked.length - favArtistMatchCount) : 0;
    const unfamiliarCount = ranked.filter(t => !isKnownLikedArtist(profile, t)).length;
    const moodMatchedCount = targeted ? ranked.filter(t => waveMoodFit(t, target) > 0).length : unfamiliarCount;
    const needsFavoritesExpansion = isFavorites && (favArtistMatchCount < 8 || similarMatchCount < 10);
    const needsGeneralExpansion = !isFavorites && (ranked.length < (targeted ? 20 : 32) || unfamiliarCount < 24 || (targeted && moodMatchedCount < 18) || cursor > 0 || isReplenish);

    if (needsFavoritesExpansion || needsGeneralExpansion) {
      const expansionTasks = [];
      const secondHopPool = ranked.filter(t =>
        !seedIds.has(String(t.id))
        && !(isFavorites ? isFavoriteArtistTrack(profile, t) : isKnownLikedArtist(profile, t))
        && !waveCache.recentHopIds.has(String(t.id))
        && hasCredibleDiscoveryEngagement(t, { minPlays: 300, minLikes: 8 }));
      const hopFallback = ranked.filter(t =>
        !seedIds.has(String(t.id))
        && !waveCache.recentHopIds.has(String(t.id))
        && hasCredibleDiscoveryEngagement(t, { minPlays: 150, minLikes: 4 }));
      const hopSource = secondHopPool.length ? secondHopPool : (hopFallback.length ? hopFallback : ranked.filter(t => !seedIds.has(String(t.id))));
      const secondHopSeeds = hopSource
        .filter(t => !targeted || waveMoodFit(t, target) > 0)
        .slice(0, isFavorites ? (similarMatchCount < 10 ? 2 : 0) : ((cursor > 0 || isReplenish) ? 3 : 2));

      waveCache.rememberHops(secondHopSeeds);

      for (const hop of secondHopSeeds) {
        expansionTasks.push((async () => {
          const hopFit = waveMoodFit(hop, target);
          const list = await waveCache.getRelated(hop.id, api);
          list.slice(0, 40).forEach((track, rank) => {
            recordCandidate(candidateMap, track, {
              sourceKey: `hop:${hop.id}`,
              isRelated: true,
              rank: rank + 3,
              seedFit: hopFit,
              fromHop: true
            });
          });
        })());
      }

      if (isFavorites && favArtistMatchCount < 8) {
        const usedArtistKeys = new Set(favArtists.map(a => a.artistKey || String(a.userId)));
        const extraFavArtists = selectFavoriteWaveArtists(profile, {
          count: 8,
          cursor: cursor + 1,
          salt,
          recentFavoriteArtists: waveCache.recentFavoriteArtists,
          dislikes
        }).filter(a => !usedArtistKeys.has(a.artistKey || String(a.userId))).slice(0, 2);
        if (extraFavArtists.length) {
          waveCache.rememberFavoriteArtists(extraFavArtists);
          for (const extraArtist of extraFavArtists) {
            expansionTasks.push(fetchFavoriteArtistCandidates(extraArtist, waveCache, api, candidateMap));
          }
        }
      } else if (!isFavorites) {
        const artistHop = secondHopSeeds.find(t =>
          t?.user_id != null
          && !isKnownLikedArtist(profile, t)
          && hasCredibleDiscoveryEngagement(t, { minPlays: 300, minLikes: 8 }));
        if (artistHop && (unfamiliarCount < 24 || cursor > 0)) {
          expansionTasks.push((async () => {
            const list = await waveCache.getArtistTracks(artistHop.user_id, api, 20);
            list.slice(0, 15).forEach((track, rank) => {
              recordCandidate(candidateMap, track, {
                sourceKey: `art:${artistHop.user_id}`,
                isRelated: false,
                rank: rank + 6,
                fromArtistCatalog: true,
                fromHop: true
              });
            });
          })());
        }
      }

      if (!isFavorites && ranked.length < (targeted ? 12 : 10)) {
        const fallbackQueries = buildTasteSearchQueries(profile, target, cursor + 1)
          .filter(q => !primaryQueries.includes(q))
          .slice(0, target === 'sad' ? 3 : 2);
        for (const q of fallbackQueries) {
          expansionTasks.push((async () => {
            const offset = waveCache.nextSearchOffset(q);
            const list = await invokeSoundCloudSearch(api, q, offset);
            list.slice(0, 30).forEach((track, rank) => {
              recordCandidate(candidateMap, track, {
                sourceKey: `q:${q}:${offset}`,
                isRelated: false,
                rank,
                fromSearch: true
              });
            });
          })());
        }
      }

      if (expansionTasks.length) {
        const expansionBudget = refreshSongKeys ? Math.max(0, deadline - Date.now()) : timeoutMs;
        await raceWithTimeout(expansionTasks, Math.min(1800, expansionBudget));
        ranked = rankWaveCandidates(candidateMap, profile, target, rankOpts);
      }
    }

    // 3. Relax served-history exclusion if fresh non-repeated discoveries are nearly exhausted
    if (ranked.length < 12 && recentServedIds.size > 0) {
      ranked = rankWaveCandidates(candidateMap, profile, target, {
        ...rankOpts,
        excludeServed: false
      });
    }

    // 4. Emergency fallback ONLY if credible candidates are scarce
    if (ranked.length < 6) {
      const relaxed = rankWaveCandidates(candidateMap, profile, target, {
        ...rankOpts,
        excludeServed: false,
        allowLowEngagement: true
      });
      const existing = new Set(ranked.map(t => String(t.id)));
      for (const t of relaxed) {
        if (!existing.has(String(t.id))) {
          ranked.push(t);
          existing.add(String(t.id));
        }
      }
    }

    // A refresh can reuse older recommendations when history exhausts the pool.
    // Keep the current queue and alternate versions of its songs excluded.
    const reusedHistory = !ranked.length && refreshSongKeys !== null;
    if (reusedHistory) {
      ranked = rankWaveCandidates(candidateMap, profile, target, {
        ...rankOpts,
        recentPlayedIds: seenIds,
        recentSongKeys: new Set([...likedSongKeys, ...refreshSongKeys]),
        excludeServed: false,
        allowLowEngagement: true
      });
    }
    return { seeds, ranked, candidateMap, reusedHistory };
  }

  function buildTrackRadioQueries(baseTrack, hopSeeds = [], cursor = 0, salt = 0) {
    const queries = [];
    const seen = new Set();
    const pushQ = (q) => {
      const cleaned = String(q || '').replace(/[#"'`]+/g, ' ').replace(/\s+/g, ' ').trim();
      if (!cleaned || cleaned.length < 2) return;
      const key = cleaned.toLowerCase();
      if (seen.has(key)) return;
      seen.add(key);
      queries.push(cleaned);
    };

    const baseGenre = waveGenreKey(baseTrack);
    if (baseGenre) pushQ(baseGenre);
    for (const tag of parseTrackTags(baseTrack?.tag_list)) {
      pushQ(tag);
    }
    for (const hop of hopSeeds) {
      const hg = waveGenreKey(hop);
      if (hg) pushQ(hg);
      for (const tag of parseTrackTags(hop?.tag_list).slice(0, 2)) {
        pushQ(tag);
      }
    }
    if (!queries.length && baseTrack?.artist) {
      pushQ(baseTrack.artist);
    }
    if (queries.length <= 1) return queries;
    const shift = Math.abs((cursor >>> 0) + (salt >>> 0)) % queries.length;
    return [...queries.slice(shift), ...queries.slice(0, shift)];
  }

  async function collectTrackRadioCandidates({
    baseTrack,
    api,
    cache,
    profile,
    seenIds = new Set(),
    recentPlayedIds = new Set(),
    recentServedIds = new Set(),
    recentSongKeys = new Set(),
    queueTracks = [],
    cursor = 0,
    salt = 0,
    isReplenish = false,
    dislikes = null,
    timeoutMs = 2600
  }) {
    if (!baseTrack || baseTrack.id == null) {
      return { ranked: [], candidateMap: new Map() };
    }
    const waveCache = cache || createWaveCache();
    const baseId = String(baseTrack.id);
    const effectiveProfile = profile || buildTasteProfile([], [], [baseTrack, ...queueTracks]);
    const candidateMap = new Map();
    const blockedIds = new Set(seenIds);
    blockedIds.add(baseId);
    for (const qTrack of (Array.isArray(queueTracks) ? queueTracks : [])) {
      if (qTrack?.id != null) blockedIds.add(String(qTrack.id));
    }
    const blockedSongKeys = new Set(recentSongKeys || []);
    for (const k of collectSongKeys([baseTrack, ...(Array.isArray(queueTracks) ? queueTracks : [])])) {
      blockedSongKeys.add(k);
    }

    const pickDiverseHops = (pool, count) => {
      const valid = (Array.isArray(pool) ? pool : []).filter(t =>
        t && t.id != null && String(t.id) !== baseId && !isAiSlopTrack(t) && !isDislikedTrack(t, dislikes) && !recentPlayedIds.has(String(t.id))
      );
      const credible = valid.filter(t => hasCredibleDiscoveryEngagement(t, { minPlays: 200, minLikes: 5 }));
      const source = credible.length ? credible : valid;
      const scored = source.map(t => {
        const sid = String(t.id);
        const hopPenalty = waveCache.recentHopIds.has(sid) ? 1000 : 0;
        const servedPenalty = recentServedIds.has(sid) ? 200 : 0;
        const noise = hashString(`${sid}:${salt}:${cursor}`) % 199;
        return { t, score: hopPenalty + servedPenalty + noise };
      });
      scored.sort((a, b) => a.score - b.score);
      const picked = [];
      const pickedArtists = new Set();
      for (const item of scored) {
        const ak = waveArtistKey(item.t);
        if (ak && pickedArtists.has(ak) && picked.length < count) continue;
        picked.push(item.t);
        if (ak) pickedArtists.add(ak);
        if (picked.length >= count) break;
      }
      if (picked.length < count) {
        for (const item of scored) {
          if (picked.some(p => String(p.id) === String(item.t.id))) continue;
          picked.push(item.t);
          if (picked.length >= count) break;
        }
      }
      return picked;
    };

    let hopSeeds = [];
    const tasks = [];

    if (!isReplenish) {
      const baseRelated = await waveCache.getRelated(baseTrack.id, api).catch(() => []);
      baseRelated.slice(0, 50).forEach((track, rank) => {
        recordCandidate(candidateMap, track, {
          sourceKey: `rel:${baseId}`,
          isRelated: true,
          rank
        });
      });

      hopSeeds = pickDiverseHops(baseRelated, 3);
      waveCache.rememberHops(hopSeeds);
      for (const hop of hopSeeds) {
        tasks.push((async () => {
          const list = await waveCache.getRelated(hop.id, api).catch(() => []);
          list.slice(0, 40).forEach((track, rank) => {
            recordCandidate(candidateMap, track, {
              sourceKey: `hop:${hop.id}`,
              isRelated: true,
              rank: rank + 2,
              fromHop: true
            });
          });
        })());
      }
    } else {
      const queuePool = (Array.isArray(queueTracks) ? queueTracks : []).filter(t => t && t.id != null);
      const queueHops = pickDiverseHops(queuePool, 2);
      const anchors = [baseTrack, ...queueHops].filter(
        (t, idx, arr) => t?.id != null && arr.findIndex(x => String(x?.id) === String(t.id)) === idx
      );
      hopSeeds = queueHops;
      waveCache.rememberHops(queueHops);
      for (const anchor of anchors) {
        tasks.push((async () => {
          const list = await waveCache.getRelated(anchor.id, api).catch(() => []);
          list.slice(0, 40).forEach((track, rank) => {
            recordCandidate(candidateMap, track, {
              sourceKey: `rel:${anchor.id}`,
              isRelated: true,
              rank,
              fromHop: String(anchor.id) !== baseId
            });
          });
        })());
      }
    }

    const baseArtist = waveArtistKey(baseTrack);
    const artistHop = hopSeeds.find(t => t?.user_id != null && waveArtistKey(t) !== baseArtist)
      || hopSeeds.find(t => t?.user_id != null);
    if (artistHop) {
      tasks.push((async () => {
        const list = await waveCache.getArtistTracks(artistHop.user_id, api, 20).catch(() => []);
        list.slice(0, 15).forEach((track, rank) => {
          recordCandidate(candidateMap, track, {
            sourceKey: `art:${artistHop.user_id}`,
            isRelated: false,
            rank: rank + 5,
            fromArtistCatalog: true,
            fromHop: true
          });
        });
      })());
    }

    if (tasks.length) {
      await raceWithTimeout(tasks, timeoutMs);
    }

    if (candidateMap.size < 14) {
      const queries = buildTrackRadioQueries(baseTrack, hopSeeds, cursor, salt).slice(0, isReplenish ? 1 : 2);
      const searchTasks = queries.map(q => (async () => {
        const offset = waveCache.nextSearchOffset(q);
        const list = await invokeSoundCloudSearch(api, q, offset).catch(() => []);
        list.slice(0, 25).forEach((track, rank) => {
          recordCandidate(candidateMap, track, {
            sourceKey: `q:${q}:${offset}`,
            isRelated: false,
            rank: rank + 4,
            fromSearch: true
          });
        });
      })());
      if (searchTasks.length) {
        await raceWithTimeout(searchTasks, Math.min(1800, timeoutMs));
      }
    }

    const rankOpts = {
      seenIds: blockedIds,
      recentPlayedIds,
      recentServedIds,
      excludeServed: true,
      recentSongKeys: blockedSongKeys,
      seedArtists: new Set(baseArtist ? [baseArtist] : []),
      cursor,
      salt,
      allowLiked: true,
      dislikes
    };

    let ranked = rankWaveCandidates(candidateMap, effectiveProfile, 'all', rankOpts);
    if (ranked.length < 12 && recentServedIds.size > 0) {
      const relaxed = rankWaveCandidates(candidateMap, effectiveProfile, 'all', {
        ...rankOpts,
        excludeServed: false
      });
      const existing = new Set(ranked.map(t => String(t.id)));
      for (const t of relaxed) {
        if (!existing.has(String(t.id))) {
          ranked.push(t);
          existing.add(String(t.id));
        }
      }
    }

    return { ranked, candidateMap };
  }

  function pickHomeTracks(candidates, count = 5, options = {}) {
    const excludeIds = options.excludeIds instanceof Set
      ? options.excludeIds
      : new Set((Array.isArray(options.excludeIds) ? options.excludeIds : []).map(String));
    const recentList = Array.isArray(options.recentIds)
      ? options.recentIds.map(String)
      : Array.from(options.recentIds || []).map(String);
    const recentPos = new Map();
    recentList.forEach((id, idx) => recentPos.set(id, idx));

    const dislikes = options.dislikes || null;

    const unique = [];
    const seen = new Set();
    for (const t of (Array.isArray(candidates) ? candidates : [])) {
      if (!t || t.id == null || isAiSlopTrack(t) || isDislikedTrack(t, dislikes)) continue;
      const id = String(t.id);
      if (seen.has(id)) continue;
      seen.add(id);
      unique.push(t);
    }

    const shuffle = (arr) => {
      const copy = [...arr];
      for (let i = copy.length - 1; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1));
        [copy[i], copy[j]] = [copy[j], copy[i]];
      }
      return copy;
    };

    const fresh = shuffle(unique.filter(t => !excludeIds.has(String(t.id)) && !recentPos.has(String(t.id))));
    const older = unique
      .filter(t => !excludeIds.has(String(t.id)) && recentPos.has(String(t.id)))
      .sort((a, b) => recentPos.get(String(a.id)) - recentPos.get(String(b.id)));
    const fallback = shuffle(unique.filter(t => excludeIds.has(String(t.id))));

    const orderedPool = [...fresh, ...older, ...fallback];
    const picked = [];
    const pickedIds = new Set();
    const pickedArtists = new Set();
    const pickedSongKeys = collectSongKeys(options.excludeTracks);

    for (const t of orderedPool) {
      const id = String(t.id);
      const ak = waveArtistKey(t);
      if (pickedIds.has(id)) continue;
      if (ak && pickedArtists.has(ak)) continue;
      if (hasMatchingSongKey(t, pickedSongKeys)) continue;
      picked.push(t);
      pickedIds.add(id);
      if (ak) pickedArtists.add(ak);
      for (const k of waveSongKeys(t)) pickedSongKeys.add(k);
      if (picked.length >= count) return picked;
    }

    for (const t of orderedPool) {
      const id = String(t.id);
      if (pickedIds.has(id)) continue;
      if (hasMatchingSongKey(t, pickedSongKeys)) continue;
      picked.push(t);
      pickedIds.add(id);
      for (const k of waveSongKeys(t)) pickedSongKeys.add(k);
      if (picked.length >= count) return picked;
    }

    for (const t of orderedPool) {
      const id = String(t.id);
      if (pickedIds.has(id)) continue;
      picked.push(t);
      pickedIds.add(id);
      if (picked.length >= count) break;
    }

    return picked;
  }

  function buildInstantWaveQueue({
    profile,
    mood = 'all',
    cache,
    sessionTracks = [],
    mixedTracks = [],
    seenIds = new Set(),
    recentPlayedIds = new Set(),
    recentServedIds = new Set(),
    recentSongKeys = new Set(),
    cursor = 0,
    salt = 0,
    dislikes = null,
    limit = 14
  }) {
    const target = normalizeWaveMood(mood);
    if (!profile || (!profile.pool?.length && !sessionTracks?.length && !mixedTracks?.length)) return [];

    const candidateMap = new Map();
    const seedIds = new Set(profile.pool.map(track => String(track.id)));
    const poolSources = [
      ...(cache?.getRelatedSources?.(seedIds) || []),
      ...(target === 'favorites' ? (cache?.getCachedArtistSources?.(profile.likedUserIds) || []) : []),
      { list: sessionTracks, key: 'session', isRelated: false },
      { list: mixedTracks, key: 'mixed', isRelated: false }
    ];
    for (const src of poolSources) {
      if (!Array.isArray(src.list)) continue;
      src.list.forEach((track, rank) => {
        if (!src.isRelated && !src.fromArtistCatalog && !isKnownLikedArtist(profile, track)
          && !profile.genreWeights.has(waveGenreKey(track))
          && !parseTrackTags(track?.tag_list).some(tag => profile.tagWeights.has(tag))) return;
        recordCandidate(candidateMap, track, {
          sourceKey: src.key,
          isRelated: src.isRelated,
          fromArtistCatalog: Boolean(src.fromArtistCatalog),
          rank
        });
      });
    }

    const likedSongKeys = collectSongKeys(profile?.likedTracks);
    const blockedSongKeys = new Set(recentSongKeys || []);
    for (const k of likedSongKeys) blockedSongKeys.add(k);

    const rankOpts = {
      seenIds,
      recentPlayedIds,
      recentServedIds,
      excludeServed: true,
      recentSongKeys: blockedSongKeys,
      cursor,
      salt,
      allowLiked: false,
      dislikes
    };
    const ranked = rankWaveCandidates(candidateMap, profile, target, rankOpts);

    if (target === 'favorites' && ranked.length < 4) {
      return [];
    }

    if (target === 'new') {
      return orderWaveRecommendations(ranked, limit, null, false, 1, { cursor, salt, diversifyWindow: 4 });
    }

    return blendDiscoveryWithFavorites(ranked, profile, target, limit, {
      seenIds,
      excludeIds: seenIds,
      recentPlayedIds,
      recentServedIds,
      recentSongKeys,
      cursor,
      salt,
      dislikes
    });
  }

  // Keep the existing plan across metadata refreshes, even if track objects changed.
  function planShuffle(queue, current, played, previous, shuffle, separateArtists) {
    const indices = new Map();
    const currentId = String(queue[current]?.id);
    queue.forEach((track, i) => {
      if (track?.id == null) return;
      const id = String(track.id);
      if (id !== currentId && !played.has(id) && !indices.has(id)) indices.set(id, i);
    });
    const order = [];
    for (const track of previous) {
      const id = String(track.id);
      if (indices.has(id)) {
        order.push(indices.get(id));
        indices.delete(id);
      }
    }
    for (const index of shuffle(Array.from(indices.values()))) order.push(index);
    if (!separateArtists) return order;

    const artists = order.map(index => waveArtistKey(queue[index]));
    let last = queue[current] ? waveArtistKey(queue[current]) : '';
    for (let i = 0; i < order.length; i++) {
      if (last && (!artists[i] || artists[i] === last)) {
        let j = i + 1;
        while (j < order.length && (!artists[j] || artists[j] === last)) j++;
        if (j === order.length) break;
        order.splice(i, 0, order.splice(j, 1)[0]);
        artists.splice(i, 0, artists.splice(j, 1)[0]);
      }
      last = artists[i];
    }
    return order;
  }

  return {
    planShuffle,
    WAVE_MOODS,
    normalizeWaveMood,
    waveSelectionMoods,
    toggleWaveMood,
    interleaveWaveMoods,
    createWaveResume,
    buildMixedWaveQueue,
    waveMetadataText,
    waveArtistKey,
    waveEffectiveArtists,
    waveSongKey,
    waveSongKeys,
    collectSongKeys,
    parseTrackTags,
    waveGenreKey,
    isAiSlopTrack,
    isDislikedTrack,
    analyzeTrackMood,
    waveTrackMood,
    waveMoodFit,
    matchesWaveMood,
    buildTasteProfile,
    isFavoriteArtistTrack,
    selectTasteSeeds,
    selectFavoriteWaveArtists,
    buildTasteSearchQueries,
    trackFreshnessScore,
    rankWaveCandidates,
    orderWaveRecommendations,
    selectFavoriteWaveTracks,
    composeFavoriteWaveQueue,
    blendDiscoveryWithFavorites,
    createWaveCache,
    collectWaveCandidates,
    collectTrackRadioCandidates,
    pickHomeTracks,
    buildInstantWaveQueue
  };
});
