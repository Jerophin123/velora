/** Starts the built application and the test mail server, for the desktop tests. */
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { setTimeout as sleep } from "node:timers/promises";
import { chromium } from "playwright-core";

if (process.platform !== "win32") {
  console.error("The desktop tests need Windows and WebView2.");
  process.exit(1);
}

const TARGET = resolve(import.meta.dirname, "../../target/e2e");
const EXE = join(TARGET, "velora.exe");
const SERVER = join(TARGET, "examples/serve.exe");
export const PASSWORD = "correct horse";

export const root = mkdtempSync(join(tmpdir(), "velora-e2e-"));
const certificate = join(root, "root.pem");
const running = new Set();

export const powershell = (command) =>
  execFileSync("powershell", ["-NoProfile", "-Command", command], {
    encoding: "utf8",
  }).trim();

/** Real IMAP, SMTP, POP3 and JMAP servers on this computer. */
export async function startServer(messages) {
  const child = spawn(SERVER, [certificate, String(messages)], {
    stdio: ["pipe", "pipe", "inherit"],
  });
  running.add(child);
  const lines = createInterface({ input: child.stdout })[
    Symbol.asyncIterator
  ]();
  const read = async () => JSON.parse((await lines.next()).value);
  const ports = await read();
  const ask = (command) => {
    child.stdin.write(`${JSON.stringify(command)}\n`);
    return read();
  };
  return { ports, ask };
}

async function reload(page) {
  // Reload so that errors logged before we attached are seen too.
  await page.locator("#root > *").first().waitFor();
  await page.reload();
  // Chromium drops simulated input for a moment after a load, so wait until a key gets through.
  await page.evaluate(() => {
    window.addEventListener("keydown", () => (window.acceptsInput = true), {
      once: true,
    });
  });
  while (!(await page.evaluate(() => window.acceptsInput))) {
    await page.keyboard.press("Shift");
    await sleep(50);
  }
}

/**
 * Asks the window to close, as its close button does. `taskkill` would also close a hidden window
 * that the event loop needs, and then nothing closes any more.
 */
function closeWindow(pid) {
  const code = `
    using System; using System.Text; using System.Runtime.InteropServices;
    public static class Closing {
      delegate bool Each(IntPtr window, IntPtr data);
      [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr data);
      [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
      [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder name, int size);
      [DllImport("user32.dll")] static extern bool PostMessage(IntPtr window, uint message, IntPtr a, IntPtr b);
      public static int Close(uint wanted) {
        int closed = 0;
        EnumWindows((window, data) => {
          uint pid; GetWindowThreadProcessId(window, out pid);
          var name = new StringBuilder(64); GetClassName(window, name, 64);
          if (pid == wanted && name.ToString() == "Tauri Window" && PostMessage(window, 0x10, IntPtr.Zero, IntPtr.Zero)) closed++;
          return true;
        }, IntPtr.Zero);
        return closed;
      }
    }`;
  assert.equal(
    powershell(`Add-Type -TypeDefinition '${code}'; [Closing]::Close(${pid})`),
    "1",
    "there is no window to close",
  );
}

/** What can be said about an application that did not close. */
function whyOpen(pid, profile) {
  const logs = join(profile, "logs");
  const lines = readdirSync(logs)
    .map((file) => readFileSync(join(logs, file), "utf8"))
    .join("")
    .trim()
    .split("\n");
  const state = powershell(
    `Get-Process -Id ${pid} | Format-List MainWindowTitle, Responding, CPU`,
  );
  return `the application did not close\n${state}\n${lines.slice(-12).join("\n")}`;
}

/** `settle: false` hands over the page as it starts, for measuring. */
export async function launch(profile, { settle = true, updates } = {}) {
  // Let WebView2 bind its own port. A previous launch may have used this profile.
  const endpoint = join(profile, "webview", "EBWebView", "DevToolsActivePort");
  rmSync(endpoint, { force: true });
  const started = Date.now();
  const child = spawn(EXE, {
    env: {
      ...process.env,
      VELORA_DATA_DIR: profile,
      VELORA_TEST_ROOT: certificate,
      ...(updates && { VELORA_TEST_UPDATES: updates }),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=0",
    },
  });
  running.add(child);
  child.once("exit", () => running.delete(child));

  let browser;
  let lastError;
  while (!browser) {
    assert.equal(child.exitCode, null, "the application exited during startup");
    if (Date.now() - started >= 60_000) {
      console.error("Startup diagnostics", {
        database: existsSync(join(profile, "velora.sqlite3")),
        webview: existsSync(join(profile, "webview", "EBWebView")),
        endpoint: existsSync(endpoint),
      });
      throw new Error("Could not connect to WebView2 within 60 seconds", {
        cause: lastError,
      });
    }
    try {
      const [port, path] = readFileSync(endpoint, "utf8").split(/\r?\n/);
      assert.match(port, /^\d+$/);
      assert.match(path, /^\/devtools\/browser\/[a-f0-9-]+$/i);
      browser = await chromium.connectOverCDP(`ws://127.0.0.1:${port}${path}`, {
        timeout: 5000,
      });
    } catch (error) {
      lastError = error;
      await sleep(50);
    }
  }
  let page;
  while (!(page = browser.contexts()[0]?.pages()[0])) await sleep(50);
  page.setDefaultTimeout(15_000);
  const problems = [];
  page.on("console", (message) => {
    if (message.type() !== "error") return;
    const { url, lineNumber, columnNumber } = message.location();
    problems.push(`${message.text()} (${url}:${lineNumber}:${columnNumber})`);
  });
  page.on("pageerror", (error) => problems.push(error.stack ?? String(error)));
  if (settle) await reload(page);

  return {
    page,
    problems,
    started,
    pid: child.pid,
    /** Closes the window the way a person would, and checks that the process ends cleanly. */
    async close({ titleBar = false } = {}) {
      const exited = once(child, "exit");
      if (titleBar) {
        await page
          .getByRole("button", { name: "Close window", exact: true })
          .click()
          .catch((error) => {
            if (!page.isClosed()) throw error;
          });
      } else {
        await browser.close().catch(() => undefined);
        closeWindow(child.pid);
      }
      const code = await Promise.race([
        exited.then(([code]) => code),
        sleep(15_000, "open"),
      ]);
      if (code === "open") assert.fail(whyOpen(child.pid, profile));
      assert.equal(code, 0);
    },
  };
}

export const invoke = (page, command, args) =>
  page.evaluate(
    ([name, payload]) =>
      window.__TAURI_INTERNALS__.invoke(name, payload).then(
        (value) => ({ value }),
        (error) => ({ error }),
      ),
    [command, args],
  );

export async function step(name, run) {
  await run();
  console.log(`ok  ${name}`);
}

/** Entries of this run in the Windows Credential Manager. */
export const credentials = () =>
  execFileSync("cmdkey", ["/list"], { encoding: "latin1" })
    .split(/\r?\n/)
    .filter((line) => line.includes(root.split("\\").at(-1)))
    .map((line) =>
      line.slice(line.indexOf("target=") + "target=".length).trim(),
    );

export function cleanUp() {
  for (const child of running) child.kill();
  for (const target of credentials())
    execFileSync("cmdkey", [`/delete:${target}`]);
  // WebView2 helper processes release their profile a moment after the window closes.
  rmSync(root, {
    recursive: true,
    force: true,
    maxRetries: 20,
    retryDelay: 250,
  });
}
