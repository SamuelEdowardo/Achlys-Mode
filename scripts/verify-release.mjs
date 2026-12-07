import { execSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const root = process.cwd();

function readProjectFile(rel) {
  return fs.readFileSync(path.join(root, rel), 'utf8');
}

function collectSourceFiles(dir) {
  const out = [];
  for (const entry of fs.readdirSync(path.join(root, dir), { withFileTypes: true })) {
    if (entry.name === 'node_modules' || entry.name === 'dist' || entry.name === 'target') {
      continue;
    }
    const rel = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      out.push(...collectSourceFiles(rel));
    } else if (/\.(ts|tsx|css|html|rs)$/.test(entry.name)) {
      out.push(rel);
    }
  }
  return out;
}

function relativeLuminance(hex) {
  const clean = hex.replace('#', '');
  const [r, g, b] = [0, 2, 4]
    .map((idx) => parseInt(clean.slice(idx, idx + 2), 16) / 255)
    .map((c) => (c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4)));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrastRatio(fg, bg) {
  const l1 = relativeLuminance(fg);
  const l2 = relativeLuminance(bg);
  return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
}

function runStaticSecurityAndHygieneAudit() {
  const mainCap = JSON.parse(readProjectFile('src-tauri/capabilities/default.json'));
  const overlayCap = JSON.parse(readProjectFile('src-tauri/capabilities/overlay.json'));
  for (const perm of [...mainCap.permissions, ...overlayCap.permissions]) {
    if (/shell|http|fs:allow-write/i.test(perm)) {
      throw new Error(`Disallowed Tauri capability permission found: ${perm}`);
    }
  }

  const tauriConf = JSON.parse(readProjectFile('src-tauri/tauri.conf.json'));
  if (!tauriConf.app?.security?.csp?.includes("default-src 'self'")) {
    throw new Error('Missing strict offline-first CSP in tauri.conf.json');
  }
  if (tauriConf.bundle?.windows?.nsis?.installMode !== 'currentUser') {
    throw new Error('NSIS installer must default to currentUser least-privilege mode');
  }

  const indexHtml = readProjectFile('index.html');
  if (/https?:\/\//i.test(indexHtml)) {
    throw new Error('External remote URL found in index.html');
  }

  const rustFiles = collectSourceFiles('src-tauri/src');
  const forbidden = [
    'WriteProcessMemory',
    'VirtualAllocEx',
    'CreateRemoteThread',
    'SetWindowsHookEx',
    'LoadLibrary',
    'TerminateProcess',
    'Command::new("cmd',
    'Command::new("powershell',
    'taskkill',
  ];
  for (const file of rustFiles) {
    const content = readProjectFile(file);
    for (const pattern of forbidden) {
      if (content.includes(pattern)) {
        throw new Error(`Forbidden security pattern "${pattern}" found in ${file}`);
      }
    }
  }

  const pairs = [
    // Theme 1: Abyssal Demon (Dark + Light)
    ['#F5EEF2', '#090608', 4.5],
    ['#F5EEF2', '#130D11', 4.5],
    ['#C9B7C0', '#130D11', 4.5],
    ['#A8909C', '#130D11', 4.5],
    ['#FFFFFF', '#C41838', 4.5],
    ['#FF758F', '#130D11', 4.5],
    ['#856574', '#130D11', 3.0],
    ['#160F13', '#F8F4F6', 4.5],
    ['#53424B', '#FFFFFF', 4.5],
    ['#64505B', '#F8F4F6', 4.5],
    ['#FFFFFF', '#B01230', 4.5],
    ['#9B0F2A', '#FFFFFF', 4.5],
    ['#7D6672', '#FFFFFF', 3.0],
    // Theme 2: Futuristic (Dark + Light)
    ['#EDF2F7', '#0B0E14', 4.5],
    ['#A3B1C6', '#121720', 4.5],
    ['#8A9BB2', '#121720', 4.5],
    ['#091118', '#22D3EE', 4.5],
    ['#38BDF8', '#121720', 4.5],
    ['#5E6D82', '#121720', 3.0],
    ['#0F172A', '#F1F5F9', 4.5],
    ['#475569', '#FFFFFF', 4.5],
    ['#FFFFFF', '#0369A1', 4.5],
    // Theme 3: Spectral Ghost (Dark + Light)
    ['#EDF4F8', '#0B0F13', 4.5],
    ['#B6C6D4', '#12181E', 4.5],
    ['#8FA4B6', '#12181E', 4.5],
    ['#051614', '#14B8A6', 4.5],
    ['#5EEAD4', '#12181E', 4.5],
    ['#5F7384', '#12181E', 3.0],
    ['#101920', '#F2F6F9', 4.5],
    ['#465765', '#FFFFFF', 4.5],
    ['#FFFFFF', '#0F766E', 4.5],
    ['#0F766E', '#FFFFFF', 4.5],
    // Theme 4: Sakura Pink (Velvet Berry Dark + Muted Dusty Rose Light)
    ['#F5DCE8', '#160B12', 4.5],
    ['#DFB5CA', '#21111B', 4.5],
    ['#C796B0', '#21111B', 4.5],
    ['#14070E', '#EC4899', 4.5],
    ['#FF85C2', '#21111B', 4.5],
    ['#A66088', '#21111B', 3.0],
    ['#240E1A', '#EBD3DF', 4.5],
    ['#532C41', '#F3E2EB', 4.5],
    ['#5D3249', '#EBD3DF', 4.5],
    ['#FDF2F7', '#A61452', 4.5],
    ['#8E0F44', '#F3E2EB', 4.5],
    ['#7A4360', '#F3E2EB', 3.0],
    ['#065F46', '#F3E2EB', 4.5],
    ['#B91C1C', '#F3E2EB', 4.5],
    // Semantic badges
    ['#34D399', '#130D11', 4.5],
    ['#6EE7B7', '#0F2922', 4.5],
    ['#FDE68A', '#29200E', 4.5],
    ['#FCA5A5', '#2D1419', 4.5],
    ['#047857', '#FFFFFF', 4.5],
    ['#B91C1C', '#FFFFFF', 4.5],
  ];
  for (const [fg, bg, min] of pairs) {
    const r = contrastRatio(fg, bg);
    if (r < min) {
      throw new Error(`Contrast check failed for ${fg} on ${bg}: ${r.toFixed(2)}:1 < ${min}`);
    }
  }

  const allFiles = [...collectSourceFiles('src'), ...rustFiles, 'index.html'];
  for (const file of allFiles) {
    if (readProjectFile(file).includes('\u2014')) {
      throw new Error(`Em dash character found in ${file}`);
    }
  }

  console.log(
    `[verify:release] Security, CSP, WCAG AA (${pairs.length} pairs), and em-dash audit (${allFiles.length} files): PASS`
  );
}

function runStep(label, command) {
  console.log(`\n[verify:release] ${label}...`);
  execSync(command, { stdio: 'inherit', cwd: root });
}

function measureDistSize(dir) {
  let totalBytes = 0;
  const files = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      const sub = measureDistSize(full);
      totalBytes += sub.totalBytes;
      files.push(...sub.files);
    } else {
      const size = fs.statSync(full).size;
      totalBytes += size;
      files.push({ file: path.relative(root, full), size });
    }
  }
  return { totalBytes, files };
}

runStaticSecurityAndHygieneAudit();
runStep('TypeScript & Vite production build', 'npm run build');
runStep('Frontend & compatibility Vitest suite', 'npm test');

const distDir = path.join(root, 'dist');
if (fs.existsSync(distDir)) {
  const { totalBytes, files } = measureDistSize(distDir);
  console.log(
    `\n[verify:release] Frontend dist bundle: ${(totalBytes / 1024).toFixed(2)} KB across ${files.length} files.`
  );
}

console.log('\n[verify:release] Windows native verification checklist (requires MSVC Build Tools):');
console.log('  1. Run: cargo test --manifest-path "src-tauri/Cargo.toml"');
console.log('  2. Run: npx tauri build (produces NSIS currentUser installer)');
console.log(
  '  3. Manual compatibility matrix: Valorant + Riot Vanguard (Competitive), Roblox, 4 GB / 8 GB RAM laptops.'
);
