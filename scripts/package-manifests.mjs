#!/usr/bin/env node
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';

const REPO = 'godfathermurphy/DVR-Launcher';
const HOME = `https://github.com/${REPO}`;
const DESC = 'Every GTA VI PC port in one launcher';
const LICENSE = 'GPL-3.0-or-later';

export function manifests(latest) {
  const version = latest.version;
  if (!/^\d+\.\d+\.\d+$/.test(version ?? '')) throw new Error(`latest.json: bad version ${version}`);
  const find = (test, what, optional = false) => {
    const asset = latest.assets.find((a) => test(a.name));
    if (!asset && optional) return null;
    if (!asset) throw new Error(`latest.json: no ${what}`);
    if (!/^[0-9a-f]{64}$/.test(asset.sha256)) throw new Error(`latest.json: bad sha256 for ${asset.name}`);
    return asset;
  };
  const exe = find((n) => n === 'DVR-Launcher.exe', 'DVR-Launcher.exe');
  const dmg = find((n) => n.endsWith('.dmg'), '.dmg', true);
  const download = (name) => `${HOME}/releases/download/v${version}/${name}`;

  const scoop =
    JSON.stringify(
      {
        version,
        description: DESC,
        homepage: HOME,
        license: LICENSE,
        notes: 'DVR Launcher updates itself; `scoop update dvr-launcher` also works.',
        url: download(exe.name),
        hash: exe.sha256,
        bin: 'DVR-Launcher.exe',
        shortcuts: [['DVR-Launcher.exe', 'DVR Launcher']],
        checkver: 'github',
        autoupdate: { url: `${HOME}/releases/download/v$version/DVR-Launcher.exe` },
      },
      null,
      4,
    ) + '\n';

  if (!dmg) return { 'bucket/dvr-launcher.json': scoop };
  const dmgName = dmg.name.replace(version, '#{version}');
  const cask = `cask "dvr-launcher" do
  version "${version}"
  sha256 "${dmg.sha256}"

  url "${HOME}/releases/download/v#{version}/${dmgName}"
  name "DVR Launcher"
  desc "Community launcher for VIctory-based game projects"
  homepage "${HOME}"

  livecheck do
    url :url
    strategy :github_latest
  end

  auto_updates true
  depends_on macos: ">= :ventura"

  app "DVR Launcher.app"

  zap trash: [
    "~/Library/Application Support/DVR Launcher",
    "~/Library/Caches/com.drunkvibes.dvrlauncher",
    "~/Library/Saved Application State/com.drunkvibes.dvrlauncher.savedState",
    "~/Library/WebKit/com.drunkvibes.dvrlauncher",
  ]
end
`;

  return {
    'bucket/dvr-launcher.json': scoop,
    'Casks/dvr-launcher.rb': cask,
  };
}

if (process.argv[1]?.endsWith('package-manifests.mjs')) {
  const args = process.argv.slice(2);
  const outAt = args.indexOf('--out');
  const out = outAt >= 0 ? args[outAt + 1] : '.';
  const input = args.find((a, i) => !a.startsWith('--') && (outAt < 0 || i !== outAt + 1));
  if (!input || !out) {
    console.error('usage: node scripts/package-manifests.mjs <latest.json> [--out <repo root>]');
    process.exit(2);
  }
  const files = manifests(JSON.parse(readFileSync(input, 'utf8')));
  for (const [path, text] of Object.entries(files)) {
    const target = join(out, path);
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, text);
    console.log(`wrote ${path}`);
  }
}
