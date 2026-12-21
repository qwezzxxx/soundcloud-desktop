const { test } = require('node:test');
const assert = require('node:assert/strict');
const { planShuffle } = require('../ui/wave_engine.js');
const same = indices => indices;

test('shuffle retains planned IDs after refresh, excludes current, played and duplicate tracks', () => {
  const queue = [1, 2, 3, 4, '1', '3', 5].map(id => ({ id }));
  const planned = [{id: '4'}, {id: 9}, {id: 3}, {id: 3}];
  assert.deepEqual(planShuffle(queue, 0, new Set(['2']), planned, same, false), [3, 2, 6]);
});

test('radio separates artists when alternatives remain', () => {
  const queue = ['A', 'a', 'B', 'C', 'C'].map((artist, id) => ({ artist, id }));
  assert.deepEqual(planShuffle(queue, 0, new Set(), [], same, true), [2, 1, 3, 4]);
});

test('large shuffle plans remain stable when more songs are appended', () => {
  const queue = Array.from({length: 20000}, (_, id) => ({id}));
  const order = planShuffle(queue, 0, new Set(), [], ids => ids.reverse(), false);
  assert.equal(order.length, queue.length - 1);
  const planned = order.map(i => queue[i]);
  queue.push({id: 20000});
  assert.deepEqual(planShuffle(queue, 0, new Set(), planned, same, false), [...order, 20000]);
});
