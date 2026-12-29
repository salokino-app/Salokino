// Drives the release build of the desktop application through WebKitWebDriver
// (Linux only; needs a display, for example `xvfb-run -a`). Called by run.mjs.
import { readdirSync, readFileSync } from 'node:fs';
import { setTimeout as sleep } from 'node:timers/promises';
import { KEYS, openSession, startDriver } from './webdriver.mjs';

/** Memory of the processes started by `root`, without `root` itself. PSS
 * shares the pages of shared libraries between the processes using them. */
function memoryMiB(root) {
  const parents = new Map();
  for (const pid of readdirSync('/proc').filter(name => /^\d+$/.test(name))) {
    try {
      const stat = readFileSync(`/proc/${pid}/stat`, 'utf8');
      parents.set(
        Number(pid),
        Number(stat.slice(stat.lastIndexOf(')') + 2).split(' ')[1]),
      );
    } catch {
      // The process ended.
    }
  }
  const belongs = pid => {
    for (let p = parents.get(pid); p > 1; p = parents.get(p))
      if (p === root) return true;
    return false;
  };
  let pss = 0;
  let rss = 0;
  for (const pid of parents.keys()) {
    if (!belongs(pid)) continue;
    try {
      const rollup = readFileSync(`/proc/${pid}/smaps_rollup`, 'utf8');
      pss += Number(/^Pss:\s+(\d+)/m.exec(rollup)[1]);
      rss += Number(/^Rss:\s+(\d+)/m.exec(rollup)[1]);
    } catch {
      // The process ended.
    }
  }
  return { pss: pss / 1024, rss: rss / 1024 };
}

const summary = samples => {
  const sorted = samples.toSorted((a, b) => a - b);
  const at = q =>
    sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))];
  return {
    median: at(0.5),
    p95: at(0.95),
    min: sorted[0],
    max: at(1),
    samples: sorted.length,
  };
};

/** Time from a key press to the second frame after it, when the moved focus
 * ring is on screen. */
async function keyLatency(app, key, presses) {
  await app.run(`
    window.perf = [];
    addEventListener('keydown', () => {
      const start = performance.now();
      const from = document.activeElement;
      requestAnimationFrame(() => requestAnimationFrame(() => {
        if (document.activeElement !== from) window.perf.push(performance.now() - start);
      }));
    }, { capture: true, once: false });
  `);
  for (let i = 0; i < presses; i++) {
    await app.press(key);
    await sleep(60);
  }
  await sleep(500);
  return summary(await app.run('return window.perf.splice(0)'));
}

/** Frame intervals while the page scrolls from top to bottom. */
const SCROLL = `
  const box = document.scrollingElement.scrollHeight > innerHeight
    ? document.scrollingElement
    : [...document.querySelectorAll('*')].find(e =>
        e.scrollHeight > e.clientHeight + 100 && /auto|scroll/.test(getComputedStyle(e).overflowY));
  box.scrollTop = 0;
  const frames = [];
  let last = performance.now();
  const end = last + 5000;
  requestAnimationFrame(function step(now) {
    frames.push(now - last);
    last = now;
    box.scrollTop += 40;
    if (now < end && box.scrollTop + box.clientHeight < box.scrollHeight)
      requestAnimationFrame(step);
    else done(frames.slice(1));
  });
`;

async function launch(binary, env) {
  const { driver, base } = await startDriver(env);
  const start = performance.now();
  const app = await openSession(base, binary);
  // Each launch opens on the profile picker.
  await app.until(
    `return !!document.querySelector('[data-nav-id^="profile-"], main button')`,
  );
  const picker = performance.now() - start;
  return { app, driver, picker };
}

export async function measureUi({ binary, env, video, posters, launches = 5 }) {
  const picker = [];
  const home = [];
  let measured;
  for (let i = 0; i < launches; i++) {
    measured = await launch(binary, env);
    picker.push(measured.picker);
    const start = performance.now();
    await measured.app.press(KEYS.Enter);
    await measured.app.until(
      `return !!document.querySelector('.browse-app .poster-tile')`,
    );
    home.push(performance.now() - start);
    if (i < launches - 1) {
      await measured.app.close();
      measured.driver.kill();
      await sleep(500);
    }
  }
  const { app, driver } = measured;
  try {
    const result = {
      startupToPickerMs: summary(picker),
      pickerToHomeMs: summary(home),
    };
    await sleep(5000);
    result.memoryHomeMiB = memoryMiB(driver.pid);
    result.homeFocusMs = await keyLatency(app, KEYS.ArrowRight, 15);

    let start = performance.now();
    await app.run(
      `document.querySelector('[data-nav-id="tab-Films"]').click()`,
    );
    result.gridTiles = await app.until(`
      const tiles = document.querySelectorAll('.poster-grid .poster-tile').length;
      return document.querySelector('h1')?.textContent === 'Films' && tiles`);
    await app.wait(
      'requestAnimationFrame(() => requestAnimationFrame(() => done()))',
    );
    result.openGridMs = performance.now() - start;
    if (posters) {
      await app.until(`
        return [...document.querySelectorAll('.poster-grid .artwork')]
          .filter(a => { const box = a.getBoundingClientRect(); return box.top < innerHeight && box.bottom > 0; })
          .every(a => a.querySelector('img')?.complete)`);
      result.visibleArtworkMs = performance.now() - start;
    }
    result.scrollFrameMs = summary(await app.wait(SCROLL));
    await app.run(
      `document.querySelector('.poster-grid .poster-tile').focus()`,
    );
    result.gridFocusRightMs = await keyLatency(app, KEYS.ArrowRight, 30);
    result.gridFocusDownMs = await keyLatency(app, KEYS.ArrowDown, 60);
    await sleep(3000);
    result.memoryBrowsingMiB = memoryMiB(driver.pid);

    if (video) {
      await app
        .wait(
          `window.__TAURI_INTERNALS__.invoke('player_load', { path: arguments[0], fromStart: true })
          .then(() => done(null), error => done(String(error)))`,
          video,
        )
        .then(error => {
          if (error) throw new Error(`playback: ${error}`);
        });
      await sleep(10_000);
      result.memoryPlaybackMiB = memoryMiB(driver.pid);
      const states = await app.wait(
        `window.__TAURI_INTERNALS__.invoke('player_snapshot').then(s => done(s))`,
      );
      // A clip that did not start would make the memory figure meaningless.
      if (!states.some(s => s.name === 'time-pos' && s.value > 1))
        throw new Error('playback did not start');
    }
    return result;
  } finally {
    await app.close().catch(() => {});
    driver.kill();
  }
}
