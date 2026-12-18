/**
 * Presses the buttons of real Windows notifications. Windows shows them only for installed programs,
 * so VELORA must be installed for this, and notifications switched on.
 */
import assert from "node:assert/strict";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import {
  cleanUp,
  invoke,
  launch,
  PASSWORD,
  powershell,
  root,
  startServer,
  step,
} from "./app.mjs";

const quote = (text) => `'${text.replaceAll("'", "''")}'`;

/** Runs `then` with the notification about `subject` as `$toast`, once it is on screen. */
const onToast = (subject, then) =>
  powershell(`
    Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
    Add-Type -Name F -Namespace N -MemberDefinition '[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindowEx(System.IntPtr parent, System.IntPtr after, string name, string title);'
    $A = [Windows.Automation.AutomationElement]
    function All($in) { $in.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) }
    function Button($name) {
      All $toast | Where-Object { $_.Current.ClassName -eq 'Button' -and $_.Current.Name -eq $name } | Select-Object -First 1
    }
    function Press($element) {
      if (-not $element) { 'nothing to press'; exit }
      $element.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
      'pressed'
    }
    $toast = $null
    for ($i = 0; $i -lt 40 -and -not $toast; $i++) {
      # Windows leaves this window out when it lists windows, but finds it by name.
      $window = [N.F]::FindWindowEx([IntPtr]::Zero, [IntPtr]::Zero, 'Windows.UI.Core.CoreWindow', 'New notification')
      if ($window -ne [IntPtr]::Zero) {
        $toast = All $A::FromHandle($window) |
          Where-Object { $_.Current.ClassName -eq 'FlexibleToastView' -and $_.Current.Name.Contains(${quote(subject)}) } |
          Select-Object -First 1
      }
      if (-not $toast) { Start-Sleep -Milliseconds 150 }
    }
    if (-not $toast) { 'no notification'; exit }
    ${then}
  `);
const press = (subject, button, before = "") =>
  onToast(subject, `${before}\nPress (Button ${quote(button)})`);

const server = await startServer(3);
const app = await launch(join(root, "profile"));
const { page } = app;
let ok = false;

const endpoint = (port) => ({ host: "localhost", port, security: "tls" });
async function call(command, args) {
  const { value, error } = await invoke(page, command, args);
  assert.equal(error, undefined, JSON.stringify(error));
  return value;
}
const minimise = () =>
  powershell(`
    Add-Type -Name W -Namespace N -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr h, int c);'
    [void][N.W]::ShowWindow((Get-Process -Id ${app.pid}).MainWindowHandle, 6)`);
async function deliver(
  subject,
  { front = false, from = "Sam Field <sam@example.org>", headers = "" } = {},
) {
  if (!front) {
    minimise();
    await sleep(500);
  }
  const date = new Date().toUTCString().replace("GMT", "+0000");
  await server.ask({
    do: "deliver",
    raw: `${headers}From: ${from}\r\nTo: ann@localhost\r\nSubject: ${subject}\r\nMessage-ID: <${subject.replaceAll(" ", "-")}@x>\r\nDate: ${date}\r\n\r\nThe first words of this message.\r\n`,
  });
}
const inbox = async () =>
  (
    await call("messages_list", {
      request: {
        view: { kind: "unified", role: "inbox" },
        filter: "all",
        query: "",
        after: null,
        limit: 50,
      },
    })
  ).messages;
async function until(what, test) {
  for (let i = 0; i < 60; i += 1) {
    if (await test()) return;
    await sleep(200);
  }
  assert.fail(what);
}

try {
  await call("account_add", {
    config: {
      name: "Work",
      email: "ann@localhost",
      provider: "custom",
      protocol: "imap",
      auth: "password",
      username: "ann@localhost",
      incoming: endpoint(server.ports.imap),
      outgoing: endpoint(server.ports.smtp),
      outgoingSignIn: "same",
      outgoingUsername: "",
      syncDays: 90,
      deleteAfterDays: null,
    },
    proof: { type: "password", password: PASSWORD },
    outgoingPassword: null,
    displayName: "Ann",
  });
  const { appVersion } = await call("system_status");
  await call("settings_update", {
    patch: { setupStep: "done", undoSendSeconds: 0, seenVersion: appVersion },
  });
  await until("no mail", async () => (await inbox()).length > 0);
  await page.reload();
  await sleep(2000);

  await step("a notification shows the message and its buttons", async () => {
    await deliver("Notice one");
    const names = onToast(
      "Notice one",
      "All $toast | ForEach-Object { $_.Current.Name }",
    );
    for (const name of [
      "Sam Field",
      "The first words of this message.",
      "Send",
      "Star",
      "Delete",
      "Dismiss",
    ])
      assert.ok(names.split(/\r?\n/).includes(name), `${name} in:\n${names}`);
  });

  await step("Star and Delete work from the notification", async () => {
    assert.equal(press("Notice one", "Star"), "pressed");
    await until("it is not starred", async () =>
      (await inbox()).some((m) => m.subject === "Notice one" && m.starred),
    );
    await deliver("Notice two");
    assert.equal(press("Notice two", "Delete"), "pressed");
    await until("it is still there", async () =>
      (await inbox()).every((m) => m.subject !== "Notice two"),
    );
  });

  await step("a reply is sent from the notification", async () => {
    await deliver("Notice three");
    const write = `
      $field = All $toast | Where-Object { $_.Current.ClassName -eq 'TextBox' } | Select-Object -First 1
      $field.GetCurrentPattern([Windows.Automation.ValuePattern]::Pattern).SetValue('Written in the notification')
      Start-Sleep -Milliseconds 300`;
    assert.equal(press("Notice three", "Send", write), "pressed");
    await until("nothing was sent", async () => {
      const sent = await server.ask({ do: "sent" });
      return JSON.stringify(sent).includes("Written in the notification");
    });
  });

  await step("a click opens the message", async () => {
    await deliver("Notice four");
    assert.equal(onToast("Notice four", "Press $toast"), "pressed");
    await page
      .getByRole("article")
      .getByRole("heading", { name: "Notice four" })
      .waitFor();
  });
  await step("it also shows while VELORA is in front", async () => {
    // Windows only lets a program take the focus right after a key was pressed.
    const inFront = () =>
      powershell(`
        Add-Type -Name G -Namespace N -MemberDefinition '
          [DllImport("user32.dll")] public static extern System.IntPtr GetForegroundWindow();
          [DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr w);
          [DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr w, int how);
          [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, System.UIntPtr e);'
        $window = (Get-Process -Id ${app.pid}).MainWindowHandle
        for ($i = 0; $i -lt 10 -and [N.G]::GetForegroundWindow() -ne $window; $i++) {
          [N.G]::keybd_event(0x12, 0, 0, [System.UIntPtr]::Zero)
          [N.G]::keybd_event(0x12, 0, 2, [System.UIntPtr]::Zero)
          [void][N.G]::ShowWindow($window, 9)
          [void][N.G]::SetForegroundWindow($window)
          Start-Sleep -Milliseconds 500
        }
        [N.G]::GetForegroundWindow() -eq $window`);
    assert.equal(inFront(), "True");
    await deliver("Notice five", { front: true });
    assert.equal(press("Notice five", "Dismiss"), "pressed");

    await call("settings_update", { patch: { notifyInFront: false } });
    assert.equal(inFront(), "True");
    await deliver("Notice six", { front: true });
    await until("it did not arrive", async () =>
      (await inbox()).some((m) => m.subject === "Notice six"),
    );
    assert.equal(onToast("Notice six", "'shown'"), "no notification");
    await call("settings_update", { patch: { notifyInFront: true } });
  });

  await step("spam does not ring, but two messages both do", async () => {
    await deliver("Notice seven", {
      from: "Lucky Draw <win@example.net>",
      headers: "X-Spam-Flag: YES\r\n",
    });
    await until("it did not arrive", async () =>
      (await inbox()).some(
        (m) => m.subject === "Notice seven" && m.category === "spam",
      ),
    );
    assert.equal(onToast("Notice seven", "'shown'"), "no notification");
    await deliver("Notice eight");
    await deliver("Notice nine");
    // Windows shows them one after the other.
    assert.equal(press("Notice eight", "Dismiss"), "pressed");
    assert.equal(press("Notice nine", "Dismiss"), "pressed");
  });

  await step("it also shows while VELORA waits in the tray", async () => {
    // Closed with keep running on, the window hides and its webview gives back memory.
    await call("settings_update", { patch: { keepRunning: true } });
    const shown = powershell(`
      Add-Type -Name C -Namespace N -MemberDefinition '
        [DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr w, uint m, System.IntPtr a, System.IntPtr b);
        [DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr w);'
      $window = (Get-Process -Id ${app.pid}).MainWindowHandle
      [void][N.C]::PostMessage($window, 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
      Start-Sleep -Seconds 3
      [N.C]::IsWindowVisible($window)`);
    assert.equal(shown, "False", "the window did not go to the tray");
    await deliver("Notice ten", { front: true });
    // A click brings the window back from the tray, with the message.
    assert.equal(onToast("Notice ten", "Press $toast"), "pressed");
    await page
      .getByRole("article")
      .getByRole("heading", { name: "Notice ten" })
      .waitFor();
    await call("settings_update", { patch: { keepRunning: false } });
  });

  await step("the example in the settings shows", async () => {
    assert.equal(await call("notice_state"), true);
    await call("notice_test");
    assert.equal(onToast("Notifications work", "'shown'"), "shown");
  });
  await app.close();
  ok = true;
  console.log("Notification test passed.");
} catch (error) {
  console.error(error);
} finally {
  cleanUp();
}
process.exit(ok ? 0 : 1);
