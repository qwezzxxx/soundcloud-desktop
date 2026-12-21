'use strict';

function createWaveMotion(document, bandCount) {
  const waveLines = document.getElementById('wave-lines');
  const waveTargets = new Float32Array(bandCount);
  const waveFloor = new Float32Array(waveTargets.length);
  const wavePreviousBass = new Float32Array(2);
  let waveAttack = 0;
  let waveKick = 0;
  let waveLastFrame = null;
  let wavePhase = 0;
  let wavePulse = 0;
  let waveSwell = 0;
  let waveBody = 0;
  let waveDetail = 0;

  const waveGlow = document.getElementById('wave-glow');
  const waveBassGlow = document.getElementById('wave-bass-glow');
  const envelope = Array.from({ length: 41 }, (_, i) => Math.sin(Math.PI * i / 40) ** .76);
  const waveStrandCount = 23;
  for (let i = 0; i < waveStrandCount; i++) {
    const path = document.createElementNS(waveLines.namespaceURI, 'path');
    const depth = i / (waveStrandCount - 1);
    path.setAttribute('stroke-width', i === waveStrandCount - 1 ? 2.4 : 1 + .55 * depth);
    path.setAttribute('opacity', .23 + .73 * depth ** 1.6);
    waveLines.appendChild(path);
  }

  function drawWaveLines() {
    const baseHeight = 43 + 12 * waveBody + 14 * wavePulse + 8 * waveSwell;
    const height = baseHeight + (97 - baseHeight) * waveKick;
    // Share the bass envelope so the glow peaks with the movement.
    waveBassGlow.setAttribute('opacity', Math.min(1, waveKick * 1.35).toFixed(2));
    waveGlow.setAttribute('opacity', (.16 + .17 * waveBody + .2 * wavePulse + .12 * waveSwell + .35 * waveKick).toFixed(2));
    const count = waveLines.children.length;
    for (let i = 0; i < count; i++) {
      const strand = i / (count - 1) - .5;
      // Let the back strands follow the beat slightly later than the front.
      const lift = waveSwell + (wavePulse - waveSwell) * (strand + .5);
      const spread = 2.25 + .95 * lift + .38 * waveDetail + .32 * waveKick;
      let path = 'M0 100';
      let previous = 100;
      for (let x = 20; x <= 800; x += 20) {
        const t = x / 800;
        const phase = t * 11 - wavePhase + strand * spread;
        const bend = Math.sin(t * 7 + wavePhase * .68 - strand * 2);
        const ripple = waveDetail * .32 * Math.sin(t * 19 - wavePhase * 2.2 + strand);
        const contour = .67 * Math.sin(phase + bend * (.8 + .32 * lift)) +
          .33 * Math.sin(phase * 1.7 + ripple - strand * 3);
        // Round out the crest on a beat without clipping its tip.
        const gain = 1 + (.28 * lift + .21 * waveKick) * (1 - contour * contour);
        const y = 100 + height * envelope[x / 20] * contour * gain;
        path += ` Q${x - 20} ${previous.toFixed(1)} ${x - 10} ${((previous + y) / 2).toFixed(1)}`;
        previous = y;
      }
      path += ' Q800 100 800 100';
      waveLines.children[i].setAttribute('d', path);
    }
  }
  drawWaveLines();

  function resetWaveMotion() {
    waveTargets.fill(0);
    if (waveLastFrame === null) return;
    waveLastFrame = null;
    wavePhase = wavePulse = waveSwell = waveBody = waveDetail = 0;
    waveAttack = waveKick = 0;
    wavePreviousBass.fill(0);
    waveFloor.fill(0);
    drawWaveLines();
  }

  function animateWaveBanner(now, hasSpectrum) {
    const dt = waveLastFrame !== null ? Math.min(.1, (now - waveLastFrame) / 1000) : 1 / 60;
    waveLastFrame = now;
    // Compare each band with its own recent level so sustained bass
    // does not hide a new kick or snare. The first mel band spans 35–135 Hz.
    const riseFollow = 1 - Math.exp(-dt / .105);
    const fallFollow = 1 - Math.exp(-dt / .045);
    let hit = 0, energy = 0, treble = 0, kick = 0;
    for (let i = 0; i < waveTargets.length; i++) {
      const level = Number.isFinite(waveTargets[i]) ? Math.min(1, Math.max(0, waveTargets[i])) : 0;
      const rise = level - waveFloor[i];
      // Trigger on fresh bass energy, even over a sustained low note.
      // A held FFT frame must not retrigger the same beat.
      if (i < wavePreviousBass.length) {
        const delta = level - wavePreviousBass[i];
        wavePreviousBass[i] = hasSpectrum ? level : 0;
        if (hasSpectrum && delta > .008) {
          const onset = delta - .008 + .35 * Math.max(0, rise);
          kick = Math.max(kick, (i === 0 ? 1 : .65) * onset / (onset + .045));
        }
      }
      waveFloor[i] += rise * (rise > 0 ? riseFollow : fallFollow);
      // Amplify small attacks, leaving headroom for the next strong beat.
      const attack = Math.max(0, rise - .006);
      const weight = i === 0 ? 1 : i < 4 ? .82 : i < 8 ? .55 : .28;
      hit = Math.max(hit, weight * attack / (attack + .068));
      energy += level * level;
      if (i >= 8) treble = Math.max(treble, level);
    }
    const rms = Math.sqrt(energy / waveTargets.length);
    const body = Math.sqrt(1 - Math.exp(-3.2 * rms));
    waveBody += (body - waveBody) * (1 - Math.exp(-dt / (body > waveBody ? .045 : .18)));
    waveDetail += (treble - waveDetail) * (1 - Math.exp(-dt / .09));
    // Capture short peaks immediately. Ease the displacement over the first frames.
    waveAttack = Math.max(kick, waveAttack * Math.exp(-dt / .095));
    waveKick += (waveAttack - waveKick) * (1 - Math.exp(-dt / .016));
    const pulse = Math.min(1, hit * 1.18);
    wavePulse += (pulse - wavePulse) * (1 - Math.exp(-dt / (pulse > wavePulse ? .018 : .08)));
    waveSwell += (wavePulse - waveSwell) * (1 - Math.exp(-dt / .09));
    wavePhase += dt * (2.1 * waveBody + 1.3 * wavePulse + 1.8 * waveSwell + 4.8 * waveKick);
    drawWaveLines();
  }

  return { targets: waveTargets, draw: animateWaveBanner, reset: resetWaveMotion };
}

if (typeof module !== 'undefined') module.exports = createWaveMotion;
