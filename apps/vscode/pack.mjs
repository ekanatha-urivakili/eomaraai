// Makes the .vsix file, which is a zip with two small lists in it.
import { execFileSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const p = JSON.parse(readFileSync('package.json', 'utf8'));
const at = mkdtempSync(join(tmpdir(), 'vsix-'));
for (const f of ['package.json', 'README.md', 'out', 'media']) cpSync(f, join(at, 'extension', f), { recursive: true });
writeFileSync(join(at, '[Content_Types].xml'), '<?xml version="1.0" encoding="utf-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="json" ContentType="application/json"/><Default Extension="js" ContentType="application/javascript"/><Default Extension="svg" ContentType="image/svg+xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="md" ContentType="text/markdown"/><Default Extension="vsixmanifest" ContentType="text/xml"/></Types>');
writeFileSync(join(at, 'extension.vsixmanifest'), `<?xml version="1.0" encoding="utf-8"?><PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011"><Metadata><Identity Language="en-US" Id="${p.name}" Version="${p.version}" Publisher="${p.publisher}"/><DisplayName>${p.displayName}</DisplayName><Description xml:space="preserve">${p.description}</Description><Categories>${p.categories.join(',')}</Categories><Properties><Property Id="Microsoft.VisualStudio.Code.Engine" Value="${p.engines.vscode}"/></Properties><Icon>extension/${p.icon}</Icon></Metadata><Installation><InstallationTarget Id="Microsoft.VisualStudio.Code"/></Installation><Dependencies/><Assets><Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/><Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/README.md" Addressable="true"/><Asset Type="Microsoft.VisualStudio.Services.Icons.Default" Path="extension/${p.icon}" Addressable="true"/></Assets></PackageManifest>`);
const out = resolve(`eomara-${p.version}.vsix`);
rmSync(out, { force: true });
if (process.platform === 'win32') {
  // The tar of Windows writes a zip when the name ends in .zip.
  const zip = out + '.zip';
  execFileSync(join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe'), ['-a', '-cf', zip, '*'], { cwd: at });
  renameSync(zip, out);
} else execFileSync('zip', ['-qr', out, '.'], { cwd: at });
cpSync(out, resolve('eomara.vsix')); // the name that the desktop app takes it by
rmSync(at, { recursive: true });
console.log(out);
