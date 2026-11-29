import { readFile } from 'node:fs/promises';
import { expect, test } from '@playwright/test';
import { call, clickUi, ready } from './helpers.js';

const idef0 = JSON.stringify({ format: 'erlu' });
const example = await readFile(new URL('../../examples/order-fulfilment.dfd', import.meta.url), 'utf8');

async function clickCanvas(page, x, y) {
 const target = await page.evaluate(() => window.erluRuntime.uiSnapshot().targets['dfd.canvas']);
 const canvas = await page.locator('#erlu').boundingBox();
 const scale = Number(target.value);
 await page.mouse.click(canvas.x + target.x + target.width / 2 + x * scale,
  canvas.y + target.y + target.height / 2 + y * scale);
}

test('DFD editor creates a document and opens a decomposition on the canvas', async ({ page }) => {
 await ready(page, './editor.html');
 await clickUi(page, 'startup.new');
 await expect.poll(async () => (await call(page, 'document_state')).response.result.document.format).toBe('erlu-dfd');
 await clickUi(page, 'dfd.add.external');
 await clickCanvas(page, -68, 0);
 await clickUi(page, 'dfd.properties.save');
 await clickUi(page, 'dfd.flow');
 await clickCanvas(page, -68, 0);
 await clickCanvas(page, 0, 0);
 await clickUi(page, 'dfd.properties.title');
 await page.keyboard.insertText('Order request');
 await clickUi(page, 'dfd.properties.save');
 await expect.poll(async () => Object.values((await call(page, 'document_state')).response.result.document.diagrams[1].flows)[0]?.label).toBe('Order request');

 await clickCanvas(page, 0, 0);
 await clickUi(page, 'dfd.decompose');
 await expect.poll(async () => (await call(page, 'document_state')).response.result.view.diagram).not.toBe(1);
 await clickUi(page, 'dfd.style');
 await clickUi(page, 'dfd.style.yourdon');
 await expect.poll(async () => (await call(page, 'document_state')).response.result.document.style).toBe('yourdon_demarco');
 expect((await call(page, 'validate')).response.result.map(item => item.code)).toContain('dfd_unconnected_boundary');
 await call(page, 'undo');
 expect((await call(page, 'document_state')).response.result.document.style).toBe('gane_sarson');
 await call(page, 'redo');
 expect((await call(page, 'document_state')).response.result.document.style).toBe('yourdon_demarco');
});

test('DFD SDK validates and edits a composite balance, then reopens the saved JSON', async ({ page }) => {
 await ready(page, './editor.html');
 expect((await call(page, 'document_open', { json: example, discard: true })).ok).toBe(true);
 await clickUi(page, 'menu.ai');
 await clickUi(page, 'ai.enabled');
 await clickUi(page, 'ai.origin');
 await page.keyboard.insertText(new URL(page.url()).origin);
 await expect.poll(() => page.evaluate(() => window.erluRuntime.connectionStatus().enabled)).toBe(true);

 const result = await page.evaluate(async () => {
  const { connect } = await import('./sdk/erlu-agent.js');
  const agent = await connect(window, location.origin, { timeout: 5000 });
  try {
   const before = await agent.call('validate');
   await agent.call('objects_delete', { ids: [16] }, before.revision);
   const broken = await agent.call('validate');
   await agent.call('undo');
   const fixed = await agent.call('validate');
   const file = (await agent.call('document_serialize')).result.json;
   await agent.call('document_open', { json: file, discard: true });
   const pdf = (await agent.call('export_pdf', { all: true })).result.bytes;
   const markdown = (await agent.call('export_markdown')).result.text;
   return { before: before.result, broken: broken.result.map(d => d.code), fixed: fixed.result,
    format: JSON.parse(file).format, pdf: String.fromCharCode(...pdf.slice(0, 4)), markdown };
  } finally { agent.close(); }
 });
 expect(result.before).toEqual([]);
 expect(result.broken).toContain('dfd_missing_component');
 expect(result.fixed).toEqual([]);
 expect(result.format).toBe('erlu-dfd');
 expect(result.pdf).toBe('%PDF');
 expect(result.markdown).toContain('Data dictionary');
});

test('browser recovery restores an unsaved DFD and its dirty state', async ({ page }) => {
 await ready(page, './editor.html');
 await call(page, 'document_open', { json: example, discard: true });
 await call(page, 'dfd_edit', { edit: { operation: 'style', style: 'yourdon_demarco' } });
 await expect.poll(() => page.evaluate(() => new Promise((resolve, reject) => {
  const connection = indexedDB.open('erlu', 1);
  connection.onerror = () => reject(connection.error);
  connection.onsuccess = () => {
   const db = connection.result;
   const request = db.transaction('recovery').objectStore('recovery').get('current-dfd');
   request.onerror = () => { db.close(); reject(request.error); };
   request.onsuccess = () => { const value = JSON.parse(request.result ?? 'null'); db.close(); resolve(value?.document?.style); };
  };
 }))).toBe('yourdon_demarco');
 page.on('dialog', dialog => dialog.accept());
 await page.reload();
 await page.locator('#recovery').getByRole('button', { name: 'Restore' }).click();
 const state = (await call(page, 'document_state')).response;
 expect(state.result.document.format).toBe('erlu-dfd');
 expect(state.result.document.style).toBe('yourdon_demarco');
 expect(state.dirty).toBe(true);
});

test('DFD exposes its tools and rejects an IDEF0 document without changing state', async ({ page }) => {
 await ready(page, './');
 const specs = await page.evaluate(() => window.erluRuntime.actionSpecs().map(spec => spec.name));
 expect(specs).toContain('dfd_edit');
 expect(specs).not.toContain('block_create');
 const before = await call(page, 'document_state');
 const result = await call(page, 'document_open', { json: idef0, discard: true });
 expect(result.error.code).toBe('wrong_notation');
 expect(await call(page, 'document_state')).toEqual(before);
});

test('the editor restores the legacy unsaved DFD checkpoint', async ({ page }) => {
 await ready(page);
 await page.evaluate(example => new Promise((resolve, reject) => {
  const open = indexedDB.open('erlu', 1);
  open.onerror = () => reject(open.error);
  open.onsuccess = () => {
   const db = open.result;
   const tx = db.transaction('recovery', 'readwrite');
   const document = JSON.parse(example);
   const saved = structuredClone(document);
   document.style = 'yourdon_demarco';
   tx.objectStore('recovery').put(JSON.stringify({ recovery_version: 1, document, saved, dirty: true }), 'current');
   tx.oncomplete = () => { db.close(); resolve(); };
   tx.onabort = () => reject(tx.error);
  };
 }), example);

 await page.reload();
 await page.locator('#recovery').getByRole('button', { name: 'Restore' }).click();
 const state = (await call(page, 'document_state')).response;
 expect(state.result.document.style).toBe('yourdon_demarco');
 expect(state.dirty).toBe(true);
});

test('web locales use translated controls and preserve the DFD document', async ({ page }) => {
 await ready(page, './?lang=ko-KR');
 await expect(page.locator('#editor-language option')).toHaveCount(15);
 await expect(page.locator('#editor-language')).toHaveValue('ko');
 await expect(page).toHaveTitle('erlu DFD 편집기');
 const downloads = page.locator('#desktop-downloads');
 const summary = downloads.locator('summary');
 await expect(summary).toHaveText('데스크톱용 다운로드');
 await summary.click();
 const base = 'https://github.com/ErLu-IDEF0-Editor/erlu-dfd/releases/latest/download/';
 for (const [platform, archive] of [
  ['Linux', 'erlu-dfd-x86_64-unknown-linux-gnu.tar.gz'],
  ['Windows', 'erlu-dfd-x86_64-pc-windows-msvc.zip'],
  ['macOS', 'erlu-dfd-universal-apple-darwin.zip'],
 ]) {
  await expect(downloads.getByRole('link', { name: platform })).toHaveAttribute('href', base + archive);
 }
 await summary.click();
 expect(await page.evaluate(() => window.erluRuntime.translate('Data flow'))).toBe('데이터 흐름');
 const original = (await call(page, 'document_state')).response.result.document;
 await page.locator('#editor-language').selectOption('ja');
 await expect(summary).toHaveText('デスクトップ版をダウンロード');
 await expect.poll(async () => (await call(page, 'document_state')).response.result.view.language).toBe('ja');
 expect(await page.evaluate(() => window.erluRuntime.translate('Data flow'))).toBe('データフロー');
 expect((await call(page, 'document_state')).response.result.document).toEqual(original);
});
