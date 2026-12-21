const OfflineLibrary = (() => {
  const saved = new Map();
  const manualQueue = new Map();
  const failed = new Set();
  const preference = 'sc_offline_auto_likes';
  const toggle = document.getElementById('offline-auto-likes');
  const list = document.getElementById('offline-tracks-list');
  const empty = document.getElementById('offline-empty');
  const count = document.getElementById('offline-count');
  const status = document.getElementById('offline-status');
  const playAll = document.getElementById('offline-play-all');
  const saveLikes = document.getElementById('offline-save-likes');
  let likes = [];
  let automatic = false;
  let loaded = false;
  let loadingLibrary = false;
  let activeKey = '';
  let accountRevision = 0;
  let stalled = false;
  let retryAfter = 0;
  let retryTimer;
  let message = '';
  let lastError = '';
  let renderedCount = -1;

  function localSource(track) {
    const entry = saved.get(streamCacheKey(track));
    if (!entry) return null;
    return hasLinuxNativeAudio ? entry.file_url : window.__TAURI__.core.convertFileSrc(entry.path);
  }

  function updateButton(button, key) {
    const ready = saved.has(key);
    const queued = !!key && (activeKey === key || manualQueue.has(key));
    const label = ready ? 'Доступен офлайн' : queued ? 'Сохранение…' : 'Скачать для офлайна';
    button.disabled = !getInvoke() || !key || ready || queued;
    button.title = label;
    button.setAttribute('aria-label', label);
    button.querySelector('use')?.setAttribute('href', ready ? '#offline-library-check' : '#offline-library-glyph');
  }

  function updateButtons() {
    document.querySelectorAll('.table-offline-btn').forEach(button => updateButton(button, button.dataset.key));
    const playerButton = document.getElementById('download-current-btn');
    updateButton(playerButton, streamCacheKey(playerSessionTrack));
    saveLikes.disabled = !loaded || !likes.some(track => {
      const key = streamCacheKey(track);
      return key && key !== activeKey && !saved.has(key) && !manualQueue.has(key);
    });
  }

  function render() {
    if (!getInvoke()) return;
    updateButtons();
    status.textContent = loaded ? message : (message || 'Открываем библиотеку…');
    document.getElementById('offline-liked-status').textContent = message;
    if (getActiveTabId() !== 'tab-offline') return;
    empty.hidden = !loaded || saved.size > 0;
    if (renderedCount === saved.size) {
      syncPlayback();
      return;
    }
    renderedCount = saved.size;
    const tracks = Array.from(saved.values(), entry => entry.track);
    count.textContent = String(tracks.length);
    count.hidden = playAll.hidden = tracks.length === 0;
    playAll.onclick = () => playTrack(0, tracks);
    list.innerHTML = tracks.map((track, index) => `
      <li>
        <button type="button" class="offline-track" data-offline-index="${index}" data-offline-key="${escapeMarkup(streamCacheKey(track))}">
          <span class="offline-track-control" aria-hidden="true">
            <svg class="offline-track-play" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5.5v13L19 12Z"/></svg>
            <svg class="offline-track-pause" viewBox="0 0 24 24" fill="currentColor"><path d="M7 5h4v14H7zm6 0h4v14h-4z"/></svg>
          </span>
          <img width="42" height="42" alt="" loading="lazy"
            src="${escapeMarkup(track.cover || DEFAULT_COVER)}" onerror="this.onerror=null;this.src=DEFAULT_COVER">
          <span>
            <span class="offline-track-title">${escapeMarkup(track.title)}</span>
            <span class="offline-track-artist">${escapeMarkup(track.artist)}</span>
          </span>
          <span class="offline-track-time">${escapeMarkup(track.duration)}</span>
        </button>
      </li>`).join('');
    list.onclick = event => {
      const row = event.target.closest('[data-offline-index]');
      if (!row) return;
      if (row.getAttribute('aria-current') === 'true') togglePlay();
      else playTrack(Number(row.dataset.offlineIndex), tracks);
    };
    syncPlayback();
  }

  function syncPlayback(playing = isPlaying) {
    if (getActiveTabId() !== 'tab-offline') return;
    const key = streamCacheKey(playerSessionTrack);
    const row = key && list.querySelector(`[data-offline-key="${CSS.escape(key)}"]`);
    const previous = list.querySelector('[aria-current="true"]');
    if (previous && previous !== row) {
      previous.removeAttribute('aria-current');
      delete previous.dataset.playing;
    }
    if (row) {
      row.setAttribute('aria-current', 'true');
      row.dataset.playing = String(playing);
    }
  }

  function remember(entry) {
    saved.set(streamCacheKey(entry.track), entry);
  }

  async function drain() {
    if (!loaded || activeKey || stalled || Date.now() < retryAfter) return;
    const next = manualQueue.values().next().value || (automatic && likes.find(track => {
      const key = streamCacheKey(track);
      return key && !saved.has(key) && !failed.has(key);
    }));
    if (!next) return;
    if (!navigator.onLine) {
      message = 'Загрузки продолжатся, когда появится интернет.';
      render();
      return;
    }
    const key = streamCacheKey(next);
    const manual = manualQueue.has(key);
    manualQueue.delete(key);
    const revision = accountRevision;
    activeKey = key;
    message = `Скачивается: ${next.title || 'трек'}`;
    render();
    try {
      const entry = await getInvoke()('download_offline_track', { track: {
        ...compactSessionTrack(next),
        title: next.title || 'Трек',
        artist: next.artist || next.user?.username || '',
        duration: next.duration || '0:00',
        duration_ms: Number(next.duration_ms) || 0,
        cover: next.cover || next.artwork_url || '',
        provider: next.provider ? String(next.provider).toLowerCase() : null
      } });
      remember(entry);
      if (revision !== accountRevision) return;
      failed.delete(key);
      message = lastError;
    } catch (error) {
      if (revision !== accountRevision) return;
      lastError = `${next.title || 'Трек'}: ${error?.message || String(error)}`;
      message = lastError;
      if (/\bHTTP 429\b/u.test(message)) {
        if (manual) manualQueue.set(key, next);
        retryAfter = Date.now() + 60_000;
        clearTimeout(retryTimer);
        retryTimer = setTimeout(drain, 60_000);
      } else {
        failed.add(key);
        if (/\bHTTP 401\b|требуется FFmpeg/u.test(message)) stalled = true;
      }
    } finally {
      activeKey = '';
      render();
      void drain();
    }
  }

  function enqueue(tracks) {
    if (!getInvoke()) return;
    for (const track of tracks) {
      const key = streamCacheKey(track);
      if (key && key !== activeKey && !saved.has(key)) manualQueue.set(key, track);
    }
    stalled = false;
    lastError = '';
    render();
    void drain();
  }

  function syncLikes(tracks) {
    if (!getInvoke()) return;
    likes = tracks;
    updateButtons();
    void drain();
  }

  function resetAccount() {
    accountRevision++;
    likes = [];
    manualQueue.clear();
    failed.clear();
    stalled = false;
    lastError = message = '';
    // Keep an active rate limit, but never retry the previous account's queue.
    render();
  }

  async function loadLibrary() {
    if (!getInvoke() || loaded || loadingLibrary) return;
    loadingLibrary = true;
    try {
      const entries = await getInvoke()('list_offline_tracks');
      entries.forEach(remember);
      loaded = true;
      message = '';
    } catch (error) {
      message = `Не удалось открыть офлайн-библиотеку: ${error?.message || String(error)}`;
    } finally {
      loadingLibrary = false;
      render();
    }
    void drain();
  }

  function open() {
    render();
    void loadLibrary();
  }

  function start() {
    if (!getInvoke()) {
      toggle.disabled = true;
      return;
    }
    automatic = localStorage.getItem(preference) === 'true';
    toggle.checked = automatic;
    toggle.addEventListener('change', () => {
      automatic = toggle.checked;
      localStorage.setItem(preference, String(automatic));
      if (automatic) {
        failed.clear();
        stalled = false;
        void drain();
      }
    });
    saveLikes.addEventListener('click', () => enqueue(likes));
    document.getElementById('download-current-btn').addEventListener('click', () => enqueue([playerSessionTrack]));
    window.addEventListener('online', () => {
      stalled = false;
      failed.clear();
      message = '';
      render();
      if (!loaded) {
        void loadLibrary();
        return;
      }
      void drain();
    });
    return loadLibrary();
  }

  return { enqueue, localSource, open, start, resetAccount, syncLikes, syncPlayback, updateButton, updateButtons };
})();
