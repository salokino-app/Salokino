// The few W3C WebDriver calls the interface measurements need, against
// WebKitWebDriver (package webkit2gtk-driver), with no client library.
import { spawn } from 'node:child_process';
import { setTimeout as sleep } from 'node:timers/promises';

export const KEYS = {
  Enter: '\uE007',
  ArrowRight: '\uE014',
  ArrowDown: '\uE015',
};

export async function startDriver(env, port = 4517) {
  const driver = spawn('WebKitWebDriver', [`--port=${port}`], {
    env,
    stdio: 'ignore',
  });
  const base = `http://127.0.0.1:${port}`;
  for (let i = 0; ; i++) {
    try {
      await fetch(`${base}/status`);
      break;
    } catch (error) {
      if (i > 100)
        throw new Error('WebKitWebDriver did not start', { cause: error });
      await sleep(50);
    }
  }
  return { driver, base };
}

export async function openSession(base, binary) {
  const call = async (method, path, body) => {
    const response = await fetch(base + path, {
      method,
      headers: { 'content-type': 'application/json' },
      body: body && JSON.stringify(body),
    });
    const { value } = await response.json();
    if (!response.ok) throw new Error(`${path}: ${value.message}`);
    return value;
  };
  const { sessionId } = await call('POST', '/session', {
    capabilities: {
      alwaysMatch: {
        'webkitgtk:browserOptions': { binary, args: ['--automation'] },
      },
    },
  });
  const session = `/session/${sessionId}`;
  const run = (script, ...args) =>
    call('POST', `${session}/execute/sync`, { script, args });
  return {
    run,
    /** Runs `script`, which must call `done(value)`. */
    wait: (script, ...args) =>
      call('POST', `${session}/execute/async`, {
        script: `const done = arguments[arguments.length - 1]; ${script}`,
        args,
      }),
    async until(script, timeout = 60_000) {
      const end = Date.now() + timeout;
      for (;;) {
        const value = await run(script);
        if (value) return value;
        if (Date.now() > end) throw new Error(`timed out: ${script}`);
        await sleep(20);
      }
    },
    press: key =>
      call('POST', `${session}/actions`, {
        actions: [
          {
            type: 'key',
            id: 'keyboard',
            actions: [
              { type: 'keyDown', value: key },
              { type: 'keyUp', value: key },
            ],
          },
        ],
      }),
    close: () => call('DELETE', session),
  };
}
