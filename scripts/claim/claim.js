// The /claim bot (.github/workflows/claim.yml, through actions/github-script), after SolidCraft's.
// The decisions are pure functions (tested in claim.test.js); run() does the GitHub calls.
// Comment and pull request text is only matched against patterns, never run.
'use strict';

const LABEL = 'in progress';
const ACCEPTED = 'accepted'; // the maintainer wants it built: only then can anyone else claim it
const HOURS = 72; // a claim without a pull request
const PR_IDLE_DAYS = 14; // a claim whose pull requests got no push
const HOUR = 3600 * 1000;
const BOT = 'github-actions[bot]';

// What a comment asks for: { act, reply }. act is 'claim', 'unclaim' or null (reply only, or nothing).
// holders: who has the issue (its assignees, or the recorded claimant); coveredBy: an open pull
// request of someone else that references it; accepted: the issue has the `accepted` label.
function decide({ body, issueOpen, holders, user, canWrite, number, coveredBy, accepted }) {
  const cmd = String(body || '').trim();
  if (cmd !== '/claim' && cmd !== '/unclaim') return { act: null };
  if (!issueOpen) return { act: null, reply: 'This issue is closed, so it cannot be claimed.' };
  const others = holders.filter((a) => a !== user);
  if (cmd === '/claim') {
    if (others.length) return { act: null, reply: `${others.map((a) => '@' + a).join(', ')} has this one already.` };
    if (holders.includes(user)) return { act: null, reply: `@${user}, you have this one already.` };
    if (coveredBy) return { act: null, reply: `#${coveredBy} already covers this one.` };
    if (!accepted && !canWrite) return { act: null, reply: WAIT };
    return {
      act: 'claim',
      reply: `Claimed by @${user}. Please open a draft PR with \`Part of #${number}\` or \`Closes #${number}\` within ${HOURS} h; the claim lapses otherwise. \`/unclaim\` releases it.`,
    };
  }
  if (!holders.length) return { act: null, reply: 'Nobody has claimed this one.' };
  if (!holders.includes(user) && !canWrite) return { act: null, reply: `Only the person who claimed this, or a maintainer, can release it, @${user}.` };
  return { act: 'unclaim', reply: 'Released.' };
}

const WAIT = "This one isn't accepted yet: the maintainer first decides whether Woodwork wants it, and adds the `accepted` label. Please wait for that before starting.";

// Issue numbers a pull request claims: `(#N)` in its title, and `Closes`, `Fixes`, `Resolves` or
// `Part of` `#N` in its body. At most five, so one PR can't take the whole tracker.
function referencedIssues(title, body) {
  const found = new Set();
  for (const m of String(title || '').matchAll(/(?:^|[\s(])#(\d{1,7})\b/g)) found.add(Number(m[1]));
  const linking = /\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?|part of)\s*:?\s+#(\d{1,7})\b/gi;
  for (const m of String(body || '').matchAll(linking)) found.add(Number(m[1]));
  return [...found].filter((n) => n > 0).slice(0, 5);
}

// Open pull requests of this repo that claim issue n, from its timeline's cross-references
// (a mere mention makes one too, so the PR's text has to reference the issue).
function linkedPulls(timeline, repo, n) {
  const seen = new Map();
  for (const ev of timeline) {
    const src = ev.event === 'cross-referenced' && ev.source?.issue;
    if (src && src.pull_request && src.state === 'open' && src.repository?.full_name?.toLowerCase() === repo.toLowerCase() &&
        referencedIssues(src.title, src.body).includes(n)) seen.set(src.number, src);
  }
  return [...seen.values()].sort((a, b) => a.number - b.number);
}

// Who the bot's latest "Claimed by @user" reply names, unless the label came off after it.
// GitHub doesn't assign everyone, so for them this reply is the record of the claim.
function recordedClaimant(timeline) {
  let who = null;
  for (const ev of timeline) {
    if (ev.event === 'unlabeled' && ev.label?.name === LABEL) who = null;
    const m = ev.event === 'commented' && ev.user?.login === BOT && /^Claimed by @([A-Za-z0-9-]+)/.exec(ev.body || '');
    if (m) who = m[1];
  }
  return who;
}

// When the label was last added; the issue's update time if the timeline doesn't say.
function labeledAt(timeline, updatedAt) {
  let at = null;
  for (const ev of timeline) if (ev.event === 'labeled' && ev.label?.name === LABEL) at = ev.created_at;
  return Date.parse(at || updatedAt);
}

// The sweep's decision: without a pull request a claim lapses 72 h after the label; with open
// pull requests, 14 days after the newest push to any of them (lastPush in ms, null without a PR).
function lapsed({ since, lastPush, now }) {
  return lastPush == null ? now - since >= HOURS * HOUR : now - lastPush >= PR_IDLE_DAYS * 24 * HOUR;
}

async function run({ github, context, now = Date.now() }) {
  const r = context.repo;
  const repo = `${r.owner}/${r.repo}`;
  const comment = (issue_number, body) => github.rest.issues.createComment({ ...r, issue_number, body });
  const timelineOf = (issue_number) => github.paginate(github.rest.issues.listEventsForTimeline, { ...r, issue_number, per_page: 100 });
  const logins = (issue) => (issue.assignees || []).map((a) => a.login);
  const hasLabel = (issue, name = LABEL) => (issue.labels || []).some((l) => (typeof l === 'string' ? l : l.name) === name);
  const writes = async (username) => {
    const { data } = await github.rest.repos.getCollaboratorPermissionLevel({ ...r, username });
    return ['admin', 'maintain', 'write'].includes(data.role_name || data.permission);
  };
  // Assignees, or with nobody assigned but the label on, who the bot's reply names.
  const holdersOf = (issue, timeline) =>
    logins(issue).length || !hasLabel(issue) ? logins(issue) : [recordedClaimant(timeline) || 'someone'];
  const take = async (n, user) => {
    await github.rest.issues.createLabel({ ...r, name: LABEL, color: 'fbca04', description: 'Someone is working on this' }).catch((e) => {
      if (e.status !== 422) throw e; // exists
    });
    await github.rest.issues.addLabels({ ...r, issue_number: n, labels: [LABEL] });
    // Assignment can be refused; the label and the "Claimed by" reply still record the claim.
    await github.rest.issues.addAssignees({ ...r, issue_number: n, assignees: [user] }).catch(() => {});
  };
  const release = async (issue) => {
    const assignees = logins(issue);
    if (assignees.length) await github.rest.issues.removeAssignees({ ...r, issue_number: issue.number, assignees });
    await github.rest.issues.removeLabel({ ...r, issue_number: issue.number, name: LABEL }).catch((e) => {
      if (e.status !== 404) throw e;
    });
  };

  if (context.eventName === 'issue_comment') {
    const { comment: c } = context.payload;
    if (context.payload.issue.pull_request || c.user.type === 'Bot') return;
    const cmd = String(c.body).trim();
    if (cmd !== '/claim' && cmd !== '/unclaim') return;
    // The issue as it is now: the payload's copy predates the runs queued before this one.
    const { data: issue } = await github.rest.issues.get({ ...r, issue_number: context.payload.issue.number });
    const user = c.user.login;
    const timeline = issue.state === 'open' ? await timelineOf(issue.number) : [];
    const canWrite = await writes(user);
    const coveredBy = linkedPulls(timeline, repo, issue.number).find((p) => p.user?.login !== user)?.number;
    const d = decide({
      body: c.body,
      issueOpen: issue.state === 'open',
      holders: holdersOf(issue, timeline),
      user,
      canWrite,
      number: issue.number,
      coveredBy,
      accepted: hasLabel(issue, ACCEPTED),
    });
    if (d.act === 'claim') await take(issue.number, user);
    else if (d.act === 'unclaim') await release(issue);
    if (d.reply) await comment(issue.number, d.reply);
    return d;
  }

  if (context.eventName === 'pull_request_target') {
    // A pull request claims each open issue it references that nobody holds yet. Only its
    // title, body and author are read; its code is never checked out.
    const pull = context.payload.pull_request;
    const author = pull.user?.login;
    if (pull.state !== 'open' || !author || pull.user.type === 'Bot') return [];
    // Every run looks at all the references (a queued run can be replaced by a later edit's), and
    // the bot's own comments on the PR say which conflicts it was already told about.
    let told = null;
    const tell = async (n, body) => {
      told ??= (await github.paginate(github.rest.issues.listComments, { ...r, issue_number: pull.number, per_page: 100 }))
        .filter((c) => c.user?.login === BOT).map((c) => c.body || '');
      if (!told.some((b) => b.startsWith(`#${n} `) || b.includes(` #${n} first`))) await comment(pull.number, body);
    };
    let authorWrites = null;
    const claimed = [];
    for (const n of referencedIssues(pull.title, pull.body)) {
      if (n === pull.number) continue;
      const issue = await github.rest.issues.get({ ...r, issue_number: n }).then((x) => x.data, (e) => {
        if (e.status === 404 || e.status === 410) return null;
        throw e;
      });
      if (!issue || issue.pull_request || issue.state !== 'open') continue;
      const timeline = await timelineOf(n);
      const holders = holdersOf(issue, timeline);
      if (holders.includes(author)) {
        if (!hasLabel(issue)) await take(n, author);
        continue;
      }
      if (holders.length) {
        const who = holders.map((h) => (h === 'someone' ? 'someone else' : '@' + h)).join(', ');
        await tell(n, `#${n} is already claimed by ${who}. If this PR duplicates their work, please close it or offer to help there.`);
        continue;
      }
      const older = linkedPulls(timeline, repo, n).find((p) => p.number < pull.number && p.user?.login !== author);
      if (older) {
        await tell(n, `#${older.number} claimed #${n} first (the lowest-numbered open PR wins). Please close this one or offer to help there.`);
        continue;
      }
      if (!hasLabel(issue, ACCEPTED) && !(authorWrites ??= await writes(author))) {
        await tell(n, `#${n} isn't accepted yet: the maintainer first decides whether Woodwork wants it. Please wait for the \`accepted\` label before working on it.`);
        continue;
      }
      await take(n, author);
      await comment(n, `Claimed by @${author} through #${pull.number}. The claim lapses after ${PR_IDLE_DAYS} days without pushes.`);
      claimed.push(n);
    }
    return claimed;
  }

  // schedule or workflow_dispatch: the sweep.
  const issues = await github.paginate(github.rest.issues.listForRepo, { ...r, state: 'open', labels: LABEL, per_page: 100 });
  const released = [];
  for (const issue of issues) {
    if (issue.pull_request) continue;
    const timeline = await timelineOf(issue.number);
    let lastPush = null;
    for (const pr of linkedPulls(timeline, repo, issue.number)) {
      const { data } = await github.rest.pulls.get({ ...r, pull_number: pr.number });
      // When the head was pushed: when the first check suite ran on it (a commit's own date can be
      // older). Without one, the later of the commit's date and the PR's opening.
      const { data: checks } = await github.rest.checks.listSuitesForRef({ ...r, ref: data.head.sha, per_page: 100 });
      const suites = (checks.check_suites || []).map((s) => Date.parse(s.created_at)).filter((t) => t > 0);
      let pushed;
      if (suites.length) pushed = Math.min(...suites);
      else {
        const { data: commit } = await github.rest.repos.getCommit({ ...r, ref: data.head.sha });
        pushed = Math.max(Date.parse(commit.commit.committer.date), Date.parse(data.created_at));
      }
      lastPush = Math.max(lastPush ?? 0, pushed);
    }
    if (!lapsed({ since: labeledAt(timeline, issue.updated_at), lastPush, now })) continue;
    await release(issue);
    await comment(issue.number, lastPush == null
      ? `The claim lapsed: no pull request referenced this issue within ${HOURS} h. Anyone can \`/claim\` it now.`
      : `The claim lapsed: nothing was pushed to its pull request for ${PR_IDLE_DAYS} days. Anyone can \`/claim\` it now.`);
    released.push(issue.number);
  }
  return released;
}

module.exports = { LABEL, ACCEPTED, decide, referencedIssues, linkedPulls, recordedClaimant, lapsed, run };
