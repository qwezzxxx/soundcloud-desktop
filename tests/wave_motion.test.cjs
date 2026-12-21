const { test } = require('node:test');
const assert = require('node:assert/strict');
const createWaveMotion = require('../ui/wave_motion.js');

function banner() {
  const lines = { children: [], appendChild(path) { this.children.push(path); } };
  const element = () => ({ setAttribute(key, value) { this[key] = value; } });
  const nodes = { 'wave-lines': lines, 'wave-glow': element(), 'wave-bass-glow': element() };
  const motion = createWaveMotion({ getElementById: id => nodes[id], createElementNS: element }, 24);
  return {
    ...motion,
    glow: () => Number(nodes['wave-bass-glow'].opacity),
    paths: () => lines.children.map(path => path.d)
  };
}

test('only low frequency attacks light up the contours', () => {
  const wave = banner();
  wave.targets.fill(.9);
  wave.draw(0, false);
  assert.equal(wave.glow(), 0);
  wave.targets.fill(0, 0, 2);
  wave.draw(16, true);
  assert.equal(wave.glow(), 0);
  wave.targets[0] = .8;
  wave.draw(32, true);
  assert.ok(wave.glow() > .5);
  for (let t = 48; t < 900; t += 16) wave.draw(t, true);
  assert.equal(wave.glow(), 0);
});

test('reset clears both the previous frame and the buffered spectrum', () => {
  const wave = banner();
  const idle = wave.paths();
  wave.targets[0] = 1;
  wave.draw(0, true);
  wave.reset();
  assert.deepEqual(wave.paths(), idle);
  assert.equal(wave.glow(), 0);
  wave.draw(1000, true);
  assert.deepEqual(wave.paths(), idle);
});

test('invalid input cannot corrupt path coordinates or subsequent frames', () => {
  const wave = banner();
  wave.targets.set([NaN, Infinity, -1, 3]);
  wave.draw(0, true);
  assert.ok(wave.paths().every(d => !/NaN|Infinity/.test(d)));
  wave.targets[0] = .8;
  wave.draw(16, true);
  assert.ok(wave.glow() > .5);
});

for (const fps of [30, 60, 120]) {
  test('distinct bass peaks at 180 BPM, ' + fps + ' fps', () => {
    const wave = banner();
    const frames = fps / 3;
    for (let i = 0; i < frames * 6; i++) {
      const beat = i % frames;
      wave.targets[0] = beat < frames / 4 ? .95 : .18;
      wave.draw(i * 1000 / fps, true);
      if (beat === 1) assert.ok(wave.glow() > .7);
      if (beat === frames - 1) assert.ok(wave.glow() < .15);
      for (const d of wave.paths()) {
        const points = d.replace(/[MQ]/g, '').split(' ').map(Number);
        assert.ok(points.every((n, j) => n >= 0 && n <= (j % 2 ? 200 : 800)));
      }
    }
  });
}
