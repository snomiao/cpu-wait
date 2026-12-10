import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

const pkg = JSON.parse(readFileSync('package.json', 'utf8'));
const entry = resolve(pkg.bin['cpu-wait']);
const binary = process.platform === 'win32' && !process.argv[2].endsWith('.exe') ? process.argv[2]+'.exe' : process.argv[2];
const baseline = process.argv[2] === '--baseline';
const cases = [
  { args: ['--version'], out: pkg.version },
  { args: ['-V'], out: pkg.version },
  { args: ['--threshold', '101'], err: 'Error: Threshold must be between 0 and 100' },
  { args: ['-d', '-1'], err: 'Error: Duration must be a positive number' },
  { args: ['--interval', '0'], err: 'Error: Interval must be a positive number' },
  { args: ['--help'], out: 'Usage:', fallback: true },
  { args: ['--unknown-option'], err: 'unknown option', fallback: true },
  { args: ['--quiet', '-t', '99.99', '-d', '0.5', '-i', '0.05'], out: '', fallback: process.platform !== 'linux' },
  { args: ['--quiet', '-t', '100', '-d', '0', '-i', '0.01'], out: '', fallback: process.platform !== 'linux' },
];
for (const {args, out, err, fallback} of cases) {
  const expected = spawnSync(process.execPath, [entry, ...args], {encoding:'utf8', timeout:30000});
  assert.ifError(expected.error);
  assert.equal(expected.status, err ? 1 : 0, args.join(' '));
  assert.ok((err ? expected.stderr : expected.stdout).includes(err ?? out), args.join(' '));
  if (baseline) continue;
  const env = {...process.env, CPU_WAIT_PACKAGE_ROOT:process.cwd(), RUSTIFY_HANDBACK_TRACE:'1'};
  const actual = spawnSync(binary, args, {env, encoding:'utf8', timeout:30000});
  assert.ifError(actual.error);
  const marker = 'rustify: handed back to the JavaScript\n';
  assert.equal(actual.stderr.includes(marker), Boolean(fallback), args.join(' '));
  assert.deepEqual([actual.status, actual.stdout, actual.stderr.replace(marker,'')], [expected.status, expected.stdout, expected.stderr], args.join(' '));
}
console.log(cases.length+' CLI parity cases passed');
