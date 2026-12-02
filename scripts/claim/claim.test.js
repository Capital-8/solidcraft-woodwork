'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { decide, referencedIssues, linkedPulls, recordedClaimant, lapsed, run } = require('./claim.js');

const base = { body: '/claim', issueOpen: true, holders: [], user: 'ann', canWrite: false, number: 7, accepted: true };
const NOW = Date.parse('2026-11-30T12:00:00Z');
const H = 3600 * 1000;
const ago = (h) => new Date(NOW - h * H).toISOString();
const labeled = (h) => ({ event: 'labeled', label: { name: 'in progress' }, created_at: ago(h) });
const said = (body, login = 'github-actions[bot]') => ({ event: 'commented', body, user: { login } });
const xref = ({ number = 9, state = 'open', full_name = 'o/r', body = 'Closes #7', login = 'bob' } = {}) => ({
  event: 'cross-referenced',
  source: { issue: { number, state, title: 'Work', body, pull_request: {}, user: { login }, repository: { full_name } } },
});

test('/claim on a free open issue claims it', () => {
  const d = decide(base);
  assert.equal(d.act, 'claim');
  assert.match(d.reply, /^Claimed by @ann\. .*`Part of #7` or `Closes #7` within 72 h/);
  assert.equal(decide({ ...base, body: '  /claim\n' }).act, 'claim');
});

test('only the exact commands count', () => {
  for (const body of ['/claim please', 'I will /claim', '/claimed', '', null]) assert.deepEqual(decide({ ...base, body }), { act: null });
});

test('/claim on a held, covered or closed issue changes nothing', () => {
  const held = decide({ ...base, holders: ['bob'] });
  assert.equal(held.act, null);
  assert.match(held.reply, /@bob has this one/);
  assert.equal(decide({ ...base, holders: ['ann'] }).act, null);
  assert.deepEqual(decide({ ...base, coveredBy: 9 }), { act: null, reply: '#9 already covers this one.' });
  const closed = decide({ ...base, issueOpen: false });
  assert.equal(closed.act, null);
  assert.match(closed.reply, /closed/);
});

test('/claim on an issue not accepted waits for the maintainer, who can claim it', () => {
  const d = decide({ ...base, accepted: false });
  assert.equal(d.act, null);
  assert.match(d.reply, /isn't accepted yet/);
  assert.equal(decide({ ...base, accepted: false, canWrite: true }).act, 'claim');
});

test('/unclaim by the holder or a maintainer only', () => {
  const un = { ...base, body: '/unclaim', holders: ['ann'] };
  assert.deepEqual(decide(un), { act: 'unclaim', reply: 'Released.' });
  assert.equal(decide({ ...un, user: 'bob' }).act, null);
  assert.equal(decide({ ...un, user: 'bob', canWrite: true }).act, 'unclaim');
  assert.equal(decide({ ...un, holders: [] }).act, null);
});

test('a pull request references issues by title or linking words, at most five', () => {
  assert.deepEqual(referencedIssues('Worktop: units (#12)', 'Closes #7\nPart of #8\nfixes: #9\nsee #10'), [12, 7, 8, 9]);
  assert.deepEqual(referencedIssues('', 'Not in this PR: #7'), []);
  assert.deepEqual(referencedIssues('', 'Closes #1 #2, Fixes #3, Fixes #4, Fixes #5, Fixes #6, Fixes #7').length, 5);
});

test('linked pull requests are open, of this repo, and reference the issue', () => {
  const tl = [xref({ number: 11 }), xref({ number: 9 }), xref({ number: 12, state: 'closed' }),
    xref({ number: 13, full_name: 'x/fork' }), xref({ number: 14, body: 'see #7' }), xref({ number: 15, body: 'Closes #70' })];
  assert.deepEqual(linkedPulls(tl, 'O/R', 7).map((p) => p.number), [9, 11]);
});

test('the recorded claimant is the bot\'s latest "Claimed by", until the label comes off', () => {
  assert.equal(recordedClaimant([said('Claimed by @ann. Please'), said('Claimed by @eve', 'eve')]), 'ann');
  assert.equal(recordedClaimant([said('Claimed by @ann.'), { event: 'unlabeled', label: { name: 'in progress' } }]), null);
});

test('a claim lapses 72 h after the label without a PR, 14 days after the last push with one', () => {
  const since = NOW - 73 * H;
  assert.equal(lapsed({ since, lastPush: null, now: NOW }), true);
  assert.equal(lapsed({ since: NOW - 71 * H, lastPush: null, now: NOW }), false);
  assert.equal(lapsed({ since, lastPush: NOW - 13 * 24 * H, now: NOW }), false);
  assert.equal(lapsed({ since, lastPush: NOW - 15 * 24 * H, now: NOW }), true);
});

const ok = { name: 'accepted' };
const issue7 = (extra = {}) => ({ number: 7, state: 'open', assignees: [], labels: [ok], updated_at: ago(100), ...extra });

// A fake github-script client that records the writes.
function fake({ issues = [], byNumber = { 7: issue7() }, timeline = [], permission = 'read', pushed = ago(1), opened = ago(30 * 24), suites = [], prComments = [], refuseAssign = false } = {}) {
  const calls = [];
  const rec = (name) => async (a) => (calls.push([name, a]), { data: {} });
  const list = (data) => async () => ({ data });
  return {
    calls,
    github: {
      paginate: async (fn, a) => (await fn(a)).data,
      rest: {
        repos: {
          getCollaboratorPermissionLevel: async () => ({ data: { permission } }),
          getCommit: async () => ({ data: { commit: { committer: { date: pushed } } } }),
        },
        checks: { listSuitesForRef: async () => ({ data: { check_suites: suites.map((h) => ({ created_at: ago(h) })) } }) },
        pulls: { get: async () => ({ data: { head: { sha: 'abc' }, created_at: opened } }) },
        issues: {
          createLabel: async () => { throw Object.assign(new Error('exists'), { status: 422 }); },
          addAssignees: refuseAssign ? async () => { throw Object.assign(new Error('no'), { status: 422 }); } : rec('assign'),
          addLabels: rec('label'), removeAssignees: rec('unassign'), removeLabel: rec('unlabel'), createComment: rec('comment'),
          listForRepo: list(issues), listEventsForTimeline: list(timeline), listComments: list(prComments),
          get: async ({ issue_number }) => {
            if (!byNumber[issue_number]) throw Object.assign(new Error('nf'), { status: 404 });
            return { data: byNumber[issue_number] };
          },
        },
      },
    },
  };
}
const repo = { owner: 'o', repo: 'r' };
const names = (calls) => calls.map((c) => c[0]);
const event = (body, issue = {}, login = 'ann') => ({
  eventName: 'issue_comment', repo,
  payload: { issue: { number: 7, state: 'open', assignees: [], labels: [], ...issue }, comment: { body, user: { login, type: 'User' } } },
});
const pullEvent = (body, { number = 20, login = 'ann', action = 'opened', changes } = {}) => ({
  eventName: 'pull_request_target', repo,
  payload: { action, changes, pull_request: { number, state: 'open', title: 'Work', body, user: { login, type: 'User' } } },
});
const sweepEvent = { eventName: 'schedule', repo };

test('run: a claim labels, assigns and replies, also when assignment is refused', async () => {
  let w = fake();
  await run({ github: w.github, context: event('/claim') });
  assert.deepEqual(names(w.calls), ['label', 'assign', 'comment']);
  assert.deepEqual(w.calls[1][1].assignees, ['ann']);
  w = fake({ refuseAssign: true });
  await run({ github: w.github, context: event('/claim') });
  assert.deepEqual(names(w.calls), ['label', 'comment']);
});

test('run: a label without an assignee is held by the claimant the bot named', async () => {
  const timeline = [labeled(5), said('Claimed by @bob. Please open a draft PR')];
  const w = fake({ timeline, byNumber: { 7: issue7({ labels: [{ name: 'in progress' }] }) } });
  const d = await run({ github: w.github, context: event('/claim') });
  assert.match(d.reply, /@bob has this one/);
  assert.deepEqual(names(w.calls), ['comment']);
});

test('run: an open PR of someone else covers the issue', async () => {
  const w = fake({ timeline: [xref()] });
  const d = await run({ github: w.github, context: event('/claim') });
  assert.equal(d.reply, '#9 already covers this one.');
});

test('run: comments on pull requests and other text are ignored', async () => {
  const w = fake();
  await run({ github: w.github, context: event('/claim', { pull_request: {} }) });
  await run({ github: w.github, context: event('thanks') });
  assert.equal(w.calls.length, 0);
});

test('run: a maintainer releases someone else\'s claim', async () => {
  const w = fake({ permission: 'write', byNumber: { 7: issue7({ assignees: [{ login: 'bob' }] }) } });
  await run({ github: w.github, context: event('/unclaim') });
  assert.deepEqual(names(w.calls), ['unassign', 'unlabel', 'comment']);
});

test('run: a pull request claims the free issues it references', async () => {
  const w = fake({ byNumber: { 7: issue7(), 8: issue7({ number: 8, state: 'closed' }) } });
  const claimed = await run({ github: w.github, context: pullEvent('Closes #7\nPart of #8\nFixes #404') });
  assert.deepEqual(claimed, [7]);
  assert.deepEqual(names(w.calls), ['label', 'assign', 'comment']);
  assert.match(w.calls[2][1].body, /^Claimed by @ann through #20\./);
});

test('run: a pull request on an issue someone else holds, or an older PR covers, is told so', async () => {
  let w = fake({ byNumber: { 7: issue7({ assignees: [{ login: 'bob' }] }) } });
  assert.deepEqual(await run({ github: w.github, context: pullEvent('Closes #7') }), []);
  assert.equal(w.calls[0][1].issue_number, 20);
  assert.match(w.calls[0][1].body, /^#7 is already claimed by @bob/);
  w = fake({ byNumber: { 7: issue7() }, timeline: [xref({ number: 15 })] });
  assert.deepEqual(await run({ github: w.github, context: pullEvent('Closes #7') }), []);
  assert.match(w.calls[0][1].body, /^#15 claimed #7 first/);
});

test('run: the holder\'s own PR keeps the claim quietly', async () => {
  const w = fake({ byNumber: { 7: issue7({ assignees: [{ login: 'ann' }], labels: [{ name: 'in progress' }] }) } });
  assert.deepEqual(await run({ github: w.github, context: pullEvent('Closes #7') }), []);
  assert.equal(w.calls.length, 0);
});

test('run: bots\' and closed pull requests claim nothing', async () => {
  const w = fake({ byNumber: { 7: issue7() } });
  const ev = pullEvent('Closes #7');
  ev.payload.pull_request.user.type = 'Bot';
  assert.deepEqual(await run({ github: w.github, context: ev }), []);
  const closed = pullEvent('Closes #7');
  closed.payload.pull_request.state = 'closed';
  assert.deepEqual(await run({ github: w.github, context: closed }), []);
  assert.equal(w.calls.length, 0);
});

test('run: the sweep releases a claim without a PR after 72 h', async () => {
  const issues = [issue7({ assignees: [{ login: 'bob' }] })];
  const w = fake({ issues, timeline: [labeled(100)] });
  assert.deepEqual(await run({ github: w.github, context: sweepEvent, now: NOW }), [7]);
  assert.deepEqual(names(w.calls), ['unassign', 'unlabel', 'comment']);
  assert.match(w.calls[2][1].body, /no pull request referenced/);
});

test('run: the sweep keeps a claim with a recently pushed PR and releases an idle one', async () => {
  const issues = [issue7({ assignees: [{ login: 'bob' }] })];
  const timeline = [labeled(30 * 24), xref()];
  let w = fake({ issues, timeline, pushed: ago(24) });
  assert.deepEqual(await run({ github: w.github, context: sweepEvent, now: NOW }), []);
  w = fake({ issues, timeline, pushed: ago(15 * 24) });
  assert.deepEqual(await run({ github: w.github, context: sweepEvent, now: NOW }), [7]);
  assert.match(w.calls.at(-1)[1].body, /nothing was pushed to its pull request for 14 days/);
});

test('run: a /claim decides on the issue as it is now, not the queued event\'s copy', async () => {
  const w = fake({ byNumber: { 7: issue7({ assignees: [{ login: 'bob' }], labels: [{ name: 'in progress' }] }) } });
  const d = await run({ github: w.github, context: event('/claim') }); // the payload says it is free
  assert.match(d.reply, /@bob has this one/);
  assert.deepEqual(names(w.calls), ['comment']);
});

test('run: every run looks at all references, and a conflict is told once', async () => {
  const byNumber = { 7: issue7({ assignees: [{ login: 'bob' }] }), 8: issue7({ number: 8 }) };
  const told = [{ user: { login: 'github-actions[bot]' }, body: '#7 is already claimed by @bob.' }];
  const w = fake({ byNumber, prComments: told });
  const ev = pullEvent('Closes #7\nPart of #8', { action: 'edited', changes: { body: { from: 'Closes #7\nPart of #8' } } });
  assert.deepEqual(await run({ github: w.github, context: ev }), [8]); // a replaced run's reference
  assert.ok(!w.calls.some((c) => c[1].issue_number === 20));
  const fresh = fake({ byNumber });
  await run({ github: fresh.github, context: ev });
  assert.ok(fresh.calls.some((c) => c[1].issue_number === 20 && /^#7 is already claimed/.test(c[1].body)));
});

test('run: an old commit in a newly opened PR still holds the claim', async () => {
  const issues = [issue7({ assignees: [{ login: 'bob' }] })];
  const w = fake({ issues, timeline: [labeled(30 * 24), xref()], pushed: ago(30 * 24), opened: ago(24) });
  assert.deepEqual(await run({ github: w.github, context: sweepEvent, now: NOW }), []);
});

test('run: the push time is the first check suite on the head, not the commit date', async () => {
  const issues = [issue7({ assignees: [{ login: 'bob' }] })];
  const timeline = [labeled(30 * 24), xref()];
  // an old commit pushed yesterday to an old PR holds the claim
  let w = fake({ issues, timeline, pushed: ago(30 * 24), suites: [24, 2] });
  assert.deepEqual(await run({ github: w.github, context: sweepEvent, now: NOW }), []);
  // a recent-looking commit whose first check ran 15 days ago does not
  w = fake({ issues, timeline, pushed: ago(1), suites: [15 * 24, 1] });
  assert.deepEqual(await run({ github: w.github, context: sweepEvent, now: NOW }), [7]);
});

test('run: an issue not accepted is not claimed by /claim or a PR, except by a maintainer', async () => {
  const bare = { 7: issue7({ labels: [] }) };
  let w = fake({ byNumber: bare });
  const d = await run({ github: w.github, context: event('/claim') });
  assert.match(d.reply, /isn't accepted yet/);
  assert.deepEqual(names(w.calls), ['comment']);
  w = fake({ byNumber: bare });
  assert.deepEqual(await run({ github: w.github, context: pullEvent('Closes #7') }), []);
  assert.equal(w.calls[0][1].issue_number, 20);
  assert.match(w.calls[0][1].body, /^#7 isn't accepted yet/);
  w = fake({ byNumber: bare, permission: 'write' });
  assert.deepEqual(await run({ github: w.github, context: pullEvent('Closes #7') }), [7]);
});
