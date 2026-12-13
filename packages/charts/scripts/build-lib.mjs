import { execSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import * as esbuild from 'esbuild';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const pkgRoot = path.resolve(__dirname, '..');
const outDir = path.join(pkgRoot, 'dist');

fs.rmSync(outDir, { recursive: true, force: true });
fs.mkdirSync(outDir, { recursive: true });

await esbuild.build({
  entryPoints: {
    index: path.join(pkgRoot, 'src/index.ts'),
  },
  outdir: outDir,
  bundle: true,
  splitting: true,
  format: 'esm',
  target: 'es2022',
  platform: 'browser',
  sourcemap: true,
  external: ['@splash2d/web'],
});

execSync('tsc -p tsconfig.build.json', {
  cwd: pkgRoot,
  stdio: 'inherit',
});

console.log('[@splash2d/charts] Built dist/ successfully.');
