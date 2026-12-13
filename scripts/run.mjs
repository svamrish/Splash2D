#!/usr/bin/env node
import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const splashPy = path.join(__dirname, 'splash.py');

function findPython3() {
  const candidates = [];
  if (process.env.PYTHON) {
    candidates.push([process.env.PYTHON, []]);
  }
  if (process.platform === 'win32') {
    candidates.push(['py', ['-3']], ['python', []], ['python3', []]);
  } else {
    candidates.push(['python3', []], ['python', []]);
  }

  for (const [cmd, prefix] of candidates) {
    const probe = spawnSync(
      cmd,
      [...prefix, '-c', 'import sys; sys.exit(0 if sys.version_info >= (3, 9) else 1)'],
      { stdio: 'ignore' }
    );
    if (probe.status === 0) {
      return [cmd, prefix];
    }
  }
  return null;
}

export function runSplash(args) {
  const py = findPython3();
  if (!py) {
    console.error(
      '[splash] Python 3.9+ is required to run Splash scripts.\n' +
        'Install Python 3 (https://www.python.org/downloads/) or set PYTHON=/path/to/python3.'
    );
    process.exit(1);
  }
  const [cmd, prefix] = py;
  const result = spawnSync(cmd, [...prefix, '-B', splashPy, ...args], { stdio: 'inherit' });
  if (result.error) {
    console.error(`[splash] Failed to launch ${cmd}: ${result.error.message}`);
    process.exit(1);
  }
  process.exit(result.status ?? 1);
}

if (process.argv[1] && path.resolve(process.argv[1]) === path.resolve(__filename)) {
  runSplash(process.argv.slice(2));
}
