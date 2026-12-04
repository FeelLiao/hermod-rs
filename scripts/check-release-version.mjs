import { readFileSync } from 'node:fs';

const root = new URL('../', import.meta.url);
const readRepositoryFile = (path) => readFileSync(new URL(path, root), 'utf8');

const workspace = readRepositoryFile('Cargo.toml').match(/^version = "([^"]+)"/m)?.[1];
const pkg = JSON.parse(readRepositoryFile('package.json')).version;
const tauriConf = JSON.parse(readRepositoryFile('src-tauri/tauri.conf.json')).version;

if (!workspace || workspace !== pkg || workspace !== tauriConf) {
  throw new Error(
    `Keep Cargo workspace (${workspace}), package.json (${pkg}), and tauri.conf.json (${tauriConf}) versions in sync.`,
  );
}
if (!/^\d+\.\d+\.\d+$/.test(workspace)) {
  throw new Error('Installer versions require major.minor.patch.');
}
const [major, minor, patch] = workspace.split('.').map(Number);
const tag = process.env.GITHUB_REF_TYPE === 'tag' ? process.env.GITHUB_REF_NAME : undefined;
if (tag && tag !== `v${workspace}`) {
  throw new Error(`Tag ${tag} does not match version ${workspace}.`);
}
const msix = `${major + 1}.${minor}.${patch}.0`;
console.log(`Release version: ${workspace}`);
console.log(`Microsoft Store package version: ${msix}`);
