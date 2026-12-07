// Régénère les images BMP de l'installateur à partir de images.html.
// Usage (depuis la racine du dépôt) : node app/src-tauri/installateur/images-source/generer-images.mjs
// Demande Playwright (Chromium) et ImageMagick (`magick` ou `convert`) pour le passage en BMP 24 bits,
// le seul format que lisent l'installateur NSIS et WiX.
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import fs from 'node:fs';

// `require` suit NODE_PATH : Playwright peut être installé globalement (NODE_PATH=$(npm root -g)).
const { chromium } = createRequire(import.meta.url)('playwright');
const ici = path.dirname(fileURLToPath(import.meta.url));
const sortie = path.resolve(ici, '..');
const noms = {
  'nsis-cote': 'nsis-cote.bmp',
  'nsis-entete': 'nsis-entete.bmp',
  'wix-bandeau': 'wix-bandeau.bmp',
  'wix-dialogue': 'wix-dialogue.bmp',
};

const navigateur = await chromium.launch();
const page = await navigateur.newPage({ deviceScaleFactor: 1 });
await page.goto('file://' + path.join(ici, 'images.html'));
await page.evaluate(() => document.fonts.ready);
const magick = (() => { try { execFileSync('magick', ['-version']); return 'magick'; } catch { return 'convert'; } })();
for (const [id, nom] of Object.entries(noms)) {
  const png = path.join(ici, `${id}.png`);
  await page.locator(`#${id}`).screenshot({ path: png });
  execFileSync(magick, [png, '-alpha', 'off', '-type', 'TrueColor', `BMP3:${path.join(sortie, nom)}`]);
  fs.rmSync(png);
  console.log(nom);
}
await navigateur.close();
