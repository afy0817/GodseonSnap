// Stages GodseonSnap.exe, official MIT ONNX Runtime DLLs, OCR models, MSIX assets, and AppxManifest.xml, then packs .msix.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { execFileSync } from 'node:child_process';

const rootDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const pkg = JSON.parse(fs.readFileSync(path.join(rootDir, 'package.json'), 'utf8'));

function toMsixVersion(raw) {
  const m = /^v?(\d+)\.(\d+)\.(\d+)/.exec(String(raw ?? '').trim());
  if (!m) throw new Error(`Invalid semver for MSIX: ${raw}`);
  return `${m[1]}.${m[2]}.${m[3]}.0`;
}

function escapeXml(value) {
  return String(value)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&apos;');
}

function findMakeAppx() {
  if (process.env.MAKEAPPX && fs.existsSync(process.env.MAKEAPPX)) return process.env.MAKEAPPX;
  const kitsBin = path.join(process.env['ProgramFiles(x86)'] || 'C:\\Program Files (x86)', 'Windows Kits', '10', 'bin');
  if (!fs.existsSync(kitsBin)) throw new Error(`Windows Kits bin directory not found: ${kitsBin}`);
  const versions = fs
    .readdirSync(kitsBin)
    .filter((d) => /^10\./.test(d))
    .sort((a, b) => a.localeCompare(b, undefined, { numeric: true }));
  for (let i = versions.length - 1; i >= 0; i--) {
    const candidate = path.join(kitsBin, versions[i], 'x64', 'makeappx.exe');
    if (fs.existsSync(candidate)) return candidate;
  }
  throw new Error('makeappx.exe not found under Windows Kits 10');
}

const stageOnly = process.argv.includes('--stage-only');
const version = process.env.VERSION || pkg.version;
const msixVersion = toMsixVersion(version);
const identityName = process.env.MSSTORE_IDENTITY_NAME || 'GodSeon.GodseonSnap';
const publisher = process.env.MSSTORE_PUBLISHER || 'CN=FDAF052C-817C-4BBA-BD93-DF5BDCD10A92';
const publisherDisplayName = process.env.MSSTORE_PUBLISHER_DISPLAY_NAME || 'GodSeon';

const manifestTemplate = fs.readFileSync(path.join(rootDir, 'packaging', 'windows', 'AppxManifest.xml'), 'utf8');
const renderedManifest = manifestTemplate
  .replace(/__IDENTITY_NAME__/g, escapeXml(identityName))
  .replace(/__PUBLISHER__/g, escapeXml(publisher))
  .replace(/__PUBLISHER_DISPLAY_NAME__/g, escapeXml(publisherDisplayName))
  .replace(/__VERSION__/g, escapeXml(msixVersion));

const stageDir = path.join(rootDir, 'build', 'msix-stage');
fs.rmSync(stageDir, { recursive: true, force: true });
fs.mkdirSync(path.join(stageDir, 'Assets'), { recursive: true });

if (!stageOnly) {
  const exeSrc = path.join(rootDir, 'src-tauri', 'target', 'release', 'godseon-snap.exe');
  if (!fs.existsSync(exeSrc)) throw new Error(`App binary not found: ${exeSrc}`);
  const ortRoot =
    process.env.ORT_ROOT_POSIX ||
    path.join(rootDir, '.ort-win-cache', 'onnxruntime-win-x64-1.32.0');
  const ortLib = path.join(ortRoot, 'lib');

  fs.copyFileSync(exeSrc, path.join(stageDir, 'GodseonSnap.exe'));
  fs.copyFileSync(path.join(ortLib, 'onnxruntime.dll'), path.join(stageDir, 'onnxruntime.dll'));
  fs.copyFileSync(
    path.join(ortLib, 'onnxruntime_providers_shared.dll'),
    path.join(stageDir, 'onnxruntime_providers_shared.dll'),
  );
  fs.copyFileSync(path.join(ortRoot, 'LICENSE'), path.join(stageDir, 'ONNXRUNTIME-LICENSE.txt'));
  fs.copyFileSync(
    path.join(ortRoot, 'ThirdPartyNotices.txt'),
    path.join(stageDir, 'ONNXRUNTIME-THIRD-PARTY-NOTICES.txt'),
  );
  fs.copyFileSync(path.join(rootDir, 'LICENSE'), path.join(stageDir, 'LICENSE.txt'));
  fs.cpSync(path.join(rootDir, 'src-tauri', 'resources', 'ocr'), path.join(stageDir, 'resources', 'ocr'), {
    recursive: true,
  });

  if (fs.existsSync(path.join(stageDir, 'DirectML.dll'))) {
    throw new Error('Proprietary DirectML.dll must not be staged in MSIX');
  }
}

fs.cpSync(path.join(rootDir, 'packaging', 'windows', 'assets'), path.join(stageDir, 'Assets'), { recursive: true });
fs.writeFileSync(path.join(stageDir, 'AppxManifest.xml'), renderedManifest, 'utf8');

if (stageOnly) {
  console.log(`Staged MSIX manifest (${msixVersion}) at ${stageDir}`);
  process.exit(0);
}

const outDir = path.join(rootDir, 'release');
fs.mkdirSync(outDir, { recursive: true });
const outMsix = path.join(outDir, `GodseonSnap-${version}-x64.msix`);
const makeAppx = findMakeAppx();
execFileSync(makeAppx, ['pack', '/v', '/o', '/d', stageDir, '/p', outMsix], { stdio: 'inherit' });
console.log(`Packed MSIX: ${outMsix}`);
