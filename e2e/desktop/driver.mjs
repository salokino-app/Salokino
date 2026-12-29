// A small WebDriver client for the built app, run through tauri-driver
// (ADR-013). Each `startApp` gets its own X server, D-Bus session and home
// folder, so a journey never sees the user's data or another journey's.
import { execFileSync, spawn } from 'node:child_process';
import { mkdirSync, openSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';

const ELEMENT = 'element-6066-11e4-a52e-4f735466cecf';
const KEYS = {
  Enter: '\ue007',
  Escape: '\ue00c',
  Backspace: '\ue003',
  Tab: '\ue004',
  ArrowLeft: '\ue012',
  ArrowUp: '\ue013',
  ArrowRight: '\ue014',
  ArrowDown: '\ue015',
};

export const BINARY = resolve(
  process.env.SALOKINO_E2E_APP ?? 'target/debug/desktop-app',
);

function freePort() {
  return new Promise(done => {
    const server = createServer().listen(0, '127.0.0.1', () => {
      const { port } = server.address();
      server.close(() => done(port));
    });
  });
}

export async function waitFor(what, check, timeout = 20_000) {
  const deadline = Date.now() + timeout;
  let last;
  for (;;) {
    try {
      const value = await check();
      if (value) return value;
      last = undefined;
    } catch (error) {
      last = error;
    }
    if (Date.now() > deadline)
      throw new Error(`Timed out waiting for ${what}`, { cause: last });
    await sleep(100);
  }
}

/** Starts a private X server and returns its display. */
async function startX(log) {
  const server = spawn(
    'Xvfb',
    ['-displayfd', '3', '-screen', '0', '1920x1080x24', '-nolisten', 'tcp'],
    { stdio: ['ignore', log, log, 'pipe'] },
  );
  let number = '';
  server.stdio[3].on('data', chunk => (number += chunk));
  await waitFor('the X server', () => number.endsWith('\n'));
  return { server, display: `:${number.trim()}` };
}

/**
 * The state of one journey: it survives `close` and a new `startApp`, which is
 * how a restart is tested.
 */
export async function startApp(state, { env = {} } = {}) {
  const home = join(state, 'home');
  const runtime = join(state, 'runtime');
  mkdirSync(home, { recursive: true });
  mkdirSync(runtime, { recursive: true, mode: 0o700 });
  mkdirSync(join(home, '.config'), { recursive: true });
  writeFileSync(
    join(home, '.config', 'user-dirs.dirs'),
    'XDG_VIDEOS_DIR="$HOME/Videos"\n',
  );
  const log = openSync(join(state, 'app.log'), 'a');
  const x = await startX(log);
  const port = await freePort();
  const nativePort = await freePort();
  // dbus-run-session gives the app a bus with no keyring or speech daemon of
  // the person running the tests.
  // A sound server with no card: audio tracks play in real time, unheard.
  const driver = spawn(
    'dbus-run-session',
    [
      '--',
      'sh',
      '-c',
      // It stays in this process group, so that `stop` ends it too.
      'pulseaudio -n --exit-idle-time=-1 --load=module-null-sink ' +
        '--load=module-native-protocol-unix & exec "$@"',
      'sh',
      process.env.TAURI_DRIVER ?? 'tauri-driver',
      '--port',
      String(port),
      '--native-port',
      String(nativePort),
    ],
    {
      detached: true,
      stdio: ['ignore', log, log],
      env: {
        PATH: process.env.PATH,
        LANG: 'C.UTF-8',
        DISPLAY: x.display,
        HOME: home,
        XDG_CONFIG_HOME: join(home, '.config'),
        XDG_DATA_HOME: join(home, '.local', 'share'),
        XDG_CACHE_HOME: join(home, '.cache'),
        XDG_RUNTIME_DIR: runtime,
        GDK_BACKEND: 'x11',
        NO_AT_BRIDGE: '1',
        // No provider is ever contacted.
        SALOKINO_MUSIC_ENRICHMENT: 'off',
        ...env,
      },
    },
  );
  const base = `http://127.0.0.1:${port}`;
  const signal = name => {
    try {
      process.kill(-driver.pid, name);
      return true;
    } catch {
      return false;
    }
  };
  // Waits for the app to be gone, so that a restart finds its files closed.
  const stop = async () => {
    signal('SIGTERM');
    await waitFor('the app to stop', () => !signal(0), 10_000).catch(() =>
      signal('SIGKILL'),
    );
    x.server.kill();
  };

  async function call(method, path, body) {
    const response = await fetch(base + path, {
      method,
      headers: { 'content-type': 'application/json' },
      body: body && JSON.stringify(body),
      signal: AbortSignal.timeout(60_000),
    });
    const { value } = await response.json();
    if (!response.ok) throw new Error(`${value.error}: ${value.message}`);
    return value;
  }

  let session;
  try {
    await waitFor('tauri-driver', () => call('GET', '/status'));
    const created = await call('POST', '/session', {
      capabilities: {
        alwaysMatch: { 'tauri:options': { application: BINARY } },
      },
    });
    session = `/session/${created.sessionId}`;
  } catch (error) {
    await stop();
    throw error;
  }

  const script = (body, ...args) =>
    call('POST', `${session}/execute/sync`, { script: body, args });

  const app = {
    display: x.display,
    home,
    script,
    /** The text the person can read on the page. */
    text: () => script('return document.body.innerText'),
    see: (text, timeout) =>
      waitFor(
        `"${text}"`,
        async () => (await app.text()).includes(text),
        timeout,
      ),
    gone: text =>
      waitFor(`no "${text}"`, async () => !(await app.text()).includes(text)),
    async find(selector, timeout) {
      const found = await waitFor(
        selector,
        async () =>
          (
            await call('POST', `${session}/elements`, {
              using: selector.startsWith('/') ? 'xpath' : 'css selector',
              value: selector,
            })
          )[0],
        timeout,
      );
      return found[ELEMENT];
    },
    /**
     * Focuses the button or link named `name` (its aria-label, else its text
     * without the decorative parts) and presses Enter, as a remote's OK button
     * does. An open dialog is the only scope.
     */
    async press(name, { timeout } = {}) {
      await waitFor(
        `the button "${name}"`,
        () =>
          script(
            `const [name, pattern] = arguments;
             const scope = document.querySelector('dialog[open]') ?? document.body;
             const label = b => b.getAttribute('aria-label') ?? [...b.childNodes]
               .filter(n => n.getAttribute?.('aria-hidden') !== 'true')
               .map(n => n.innerText ?? n.textContent).join(' ').trim().replace(/\\s+/g, ' ');
             const wanted = b => pattern ? new RegExp(name).test(label(b)) : label(b) === name;
             const found = [...scope.querySelectorAll('button, [role=button], a, summary')]
               .find(b => wanted(b) && !b.disabled);
             found?.focus();
             return !!found && document.activeElement === found;`,
            name.source ?? name,
            name instanceof RegExp,
          ),
        timeout,
      );
      await app.key('Enter');
    },
    /** Types into the field labelled `label`, the exact label first. */
    async type(label, value) {
      const found = await waitFor(`the field "${label}"`, () =>
        script(
          `const [label] = arguments;
           const scope = document.querySelector('dialog[open]') ?? document.body;
           const labels = [...scope.querySelectorAll('label')];
           const text = l => l.textContent.trim();
           return (labels.find(l => text(l) === label)
             ?? labels.find(l => text(l).startsWith(label)))?.control ?? null;`,
          label,
        ),
      );
      const id = found[ELEMENT];
      await call('POST', `${session}/element/${id}/clear`, {});
      await call('POST', `${session}/element/${id}/value`, { text: value });
    },
    async key(...names) {
      for (const name of names) {
        const value = KEYS[name] ?? name;
        await call('POST', `${session}/actions`, {
          actions: [
            {
              type: 'key',
              id: 'keyboard',
              actions: [
                { type: 'keyDown', value },
                { type: 'keyUp', value },
              ],
            },
          ],
        });
      }
    },
    focused: () =>
      script(
        'const e = document.activeElement; return e?.getAttribute("aria-label") ?? e?.innerText ?? ""',
      ),
    /** Calls a command of the app, for what a journey only needs to read. */
    async invoke(command, args = {}) {
      const result = await call('POST', `${session}/execute/async`, {
        script: `const [command, args, done] = arguments;
          window.__TAURI_INTERNALS__.invoke(command, args)
            .then(value => done({ value }), error => done({ error: String(error) }));`,
        args: [command, args],
      });
      if (result.error) throw new Error(result.error);
      return result.value;
    },
    /**
     * Answers the native file chooser, which WebDriver cannot see, by typing
     * the path as a person would.
     */
    async chooseFile(path) {
      const screen = { ...process.env, DISPLAY: x.display };
      const xdotool = (...args) =>
        execFileSync('xdotool', args, {
          env: screen,
          encoding: 'utf8',
          stdio: ['ignore', 'pipe', 'ignore'],
        });
      const windows = () => {
        try {
          return xdotool('search', '--onlyvisible', '--name', '^Choose ')
            .trim()
            .split('\n');
        } catch {
          return [];
        }
      };
      const window = await waitFor('the file chooser', () => windows().at(-1));
      await sleep(1000);
      xdotool('windowfocus', '--sync', window);
      // A first "/" opens the location field.
      xdotool('type', '/');
      await sleep(500);
      xdotool('key', 'ctrl+a');
      xdotool('type', '--delay', '5', path);
      await sleep(500);
      // The first Return may only take a completion or enter the folder.
      await waitFor('the file chooser to close', async () => {
        if (windows().length === 0) return true;
        xdotool('key', 'Return');
        await sleep(700);
        return false;
      });
      // There is no window manager to give the focus back to the app.
      xdotool('search', '--onlyvisible', '--name', '^Salokino')
        .trim()
        .split('\n')
        .forEach(id => xdotool('windowfocus', '--sync', id));
    },
    /** The whole screen, video included: WebDriver only sees the page. */
    screenshot(file) {
      execFileSync('import', ['-window', 'root', file], {
        env: { ...process.env, DISPLAY: x.display },
      });
    },
    async close() {
      await call('DELETE', session).catch(() => {});
      await stop();
    },
  };
  return app;
}
