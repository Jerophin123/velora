/**
 * Measures the built application with a large mailbox: start, switching lists, opening messages,
 * search and scrolling. Fails if a target of docs/testing/strategy.md is missed.
 *
 *   node tests/desktop/performance.mjs [messages]
 *
 * Needs `pnpm e2e:build` first. Times include what the DevTools protocol adds.
 */
import assert from "node:assert/strict";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import {
  cleanUp,
  invoke,
  launch,
  PASSWORD,
  root,
  startServer,
} from "./app.mjs";

const count = Number(process.argv[2] ?? 20_000);
const profile = join(root, "profile");
const median = (values) =>
  values.toSorted((a, b) => a - b)[Math.floor(values.length / 2)];
const results = [];
const record = (what, values, unit, limit, lowerIsBetter = true) => {
  const middle = median(values);
  const worst = lowerIsBetter ? Math.max(...values) : Math.min(...values);
  results.push({
    what,
    median: Math.round(middle),
    worst: Math.round(worst),
    unit,
    limit,
  });
  return lowerIsBetter ? middle <= limit : middle >= limit;
};

/**
 * Runs in the page: does something and waits until the result has been painted. `done` is checked
 * once per frame.
 */
const untilPainted = (page, act, done, argument) =>
  page.evaluate(
    async ([act, done, argument]) => {
      const run = (code) => new Function("argument", code);
      const frame = () => new Promise((next) => requestAnimationFrame(next));
      const start = performance.now();
      run(act)(argument);
      while (!run(`return ${done}`)(argument)) {
        if (performance.now() - start > 15_000)
          throw new Error(`waited for ${done}`);
        await frame();
      }
      await frame();
      return performance.now() - start;
    },
    [act, done, argument],
  );

/** The content policy forbids building functions from text, so it is off for measuring only. */
async function measurable(page) {
  const session = await page.context().newCDPSession(page);
  await session.send("Page.setBypassCSP", { enabled: true });
  await page.reload();
  await page.getByRole("option").first().waitFor();
}

let ok = true;
try {
  const { ports } = await startServer(count);
  const first = await launch(profile);
  const endpoint = (port) => ({ host: "localhost", port, security: "tls" });
  const added = await invoke(first.page, "account_add", {
    config: {
      name: "ann@localhost",
      email: "ann@localhost",
      provider: "custom",
      protocol: "imap",
      auth: "password",
      username: "ann@localhost",
      incoming: endpoint(ports.imap),
      outgoing: endpoint(ports.smtp),
      outgoingSignIn: "same",
      outgoingUsername: "",
      syncDays: 90,
      deleteAfterDays: null,
    },
    proof: { type: "password", password: PASSWORD },
    outgoingPassword: null,
    displayName: "Ann",
  });
  assert.ok(added.value, JSON.stringify(added.error));
  await invoke(first.page, "settings_update", {
    patch: { setupStep: "done", startScreen: "inbox", sidebarFolded: [] },
  });
  const synced = Date.now();
  for (;;) {
    const { value } = await invoke(first.page, "storage_report", {});
    const [info] = (await invoke(first.page, "accounts_list", {})).value;
    assert.notEqual(info.status.state, "error", JSON.stringify(info.status));
    if (value.messages >= count && info.status.state === "idle") break;
    assert.ok(
      Date.now() - synced < 400_000,
      "the first download takes too long",
    );
    await sleep(250);
  }
  results.push({
    what: `First download of ${count} messages`,
    median: Math.round((Date.now() - synced) / 1000),
    unit: "s",
  });
  await first.close();

  const starts = [];
  for (let run = 0; run < 5; run += 1) {
    const app = await launch(profile, { settle: false });
    await app.page.getByRole("option").first().waitFor();
    starts.push(Date.now() - app.started);
    await app.close();
  }
  ok = record("Start until the inbox is on screen", starts, "ms", 2000) && ok;

  const { page, close } = await launch(profile);
  await measurable(page);
  const view = (name) =>
    untilPainted(
      page,
      `[...document.querySelectorAll('nav button')].find((b) => b.getAttribute('aria-label')?.startsWith(argument)).click()`,
      `document.querySelector('h1')?.textContent === argument && !document.querySelector('.skeleton')`,
      name,
    );
  const switches = [];
  for (let run = 0; run < 10; run += 1) {
    switches.push(await view("All mail"), await view("All inboxes"));
  }
  ok = record("Switch to another list", switches, "ms", 300) && ok;

  const opens = [];
  for (let index = 0; index < 15; index += 1) {
    opens.push(
      await untilPainted(
        page,
        `window.dispatchEvent(new KeyboardEvent('keydown', { key: 'j' })); window.before = document.querySelector('article h1, article h2')?.textContent`,
        `(() => { const now = document.querySelector('article h1, article h2')?.textContent; return now && now !== window.before; })()`,
      ),
    );
  }
  ok = record("Open the next message", opens, "ms", 100) && ok;

  const searches = [];
  // Each with what the first result must show. The newest message matches none of them.
  for (const [words, first] of [
    ["vienna", "Vienna"],
    ["from:priya", "Priya"],
    ["from:jonas notes", "Jonas"],
    ["oak samples", "Oak"],
    ["from:mara vienna", "Mara"],
    ["zzz", ""],
  ]) {
    searches.push(
      await untilPainted(
        page,
        `const field = document.querySelector('[role=searchbox]'); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(field, argument.words); field.dispatchEvent(new Event('input', { bubbles: true }))`,
        `(() => { const row = document.querySelector('[role=option]'); return argument.first ? row?.textContent.includes(argument.first) : !row; })()`,
        { words, first },
      ),
    );
    await untilPainted(
      page,
      `document.querySelector('[aria-label="Clear search"]').click()`,
      `document.querySelectorAll('[role=option]').length > 5`,
    );
  }
  ok = record("Search until results are on screen", searches, "ms", 500) && ok;

  const frames = await page.evaluate(async () => {
    const list = document.querySelector("[role=listbox]");
    const times = [];
    let last = await new Promise((next) => requestAnimationFrame(next));
    const end = last + 5000;
    while (last < end) {
      list.scrollTop += 60;
      const now = await new Promise((next) => requestAnimationFrame(next));
      times.push(now - last);
      last = now;
    }
    return { times, position: list.scrollTop };
  });
  assert.ok(frames.position > 5000, `scrolled only ${frames.position} px`);
  const slow = frames.times.filter((time) => time > 25).length;
  ok =
    record(
      "Scroll",
      frames.times.map((time) => 1000 / time),
      "fps",
      58,
      false,
    ) && ok;
  results.push({
    what: "Frames later than 25 ms while scrolling",
    median: Math.round((slow / frames.times.length) * 1000) / 10,
    unit: "%",
  });
  await close();
  console.table(results);
} catch (error) {
  ok = false;
  console.table(results);
  console.error(error);
} finally {
  cleanUp();
}
process.exit(ok ? 0 : 1);
