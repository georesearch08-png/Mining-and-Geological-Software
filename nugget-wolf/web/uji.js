// Uji HTML di Chromium: node web/uji.js dist/Nugget-Wolf-<versi>.html [folder gambar]
// Angka laporan dari HTML harus sama byte demi byte dengan acuan mesin native, lewat data contoh dan lewat berkas yang dipilih.
const { chromium } = require('playwright');
const fs = require('fs'), path = require('path');
const akar = path.join(__dirname, '..');
const acuan = fs.readFileSync(path.join(akar, 'nw-core/tests/acuan_ringkasan.csv'), 'utf8').replace(/\r\n/g, '\n');
const [html, gambar] = [path.resolve(process.argv[2]), process.argv[3]];
const contoh = ['komposit.csv', 'block_model.csv', 'VN_01.obj', 'VN_02.obj', 'parameter.nwolf.json'].map(n => path.join(akar, 'contoh', n));

(async () => {
  const b = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  const galat = [];
  const buka = async () => {
    const p = await b.newPage({ viewport: { width: 1440, height: 880 } });
    p.on('pageerror', e => galat.push(e.message));
    p.on('console', m => m.type() === 'error' && galat.push(m.text()));
    await p.goto('file://' + html);
    await p.waitForFunction(() => !document.getElementById('muat'), null, { timeout: 40000 });
    await p.waitForTimeout(800);
    return p;
  };
  const klik = async (p, x, y, t = 700) => { await p.mouse.move(x, y); await p.waitForTimeout(120); await p.mouse.click(x, y); await p.waitForTimeout(t); };
  const foto = (p, n) => gambar && p.screenshot({ path: path.join(gambar, n + '.png') });
  const cocok = async (p, nama) => {
    await klik(p, 403, 19);
    const [d] = await Promise.all([p.waitForEvent('download', { timeout: 15000 }), klik(p, 475, 51)]);
    const isi = fs.readFileSync(await d.path(), 'utf8').replace(/\r\n/g, '\n');
    if (isi !== acuan) throw new Error(`${nama}: laporan HTML berbeda dari acuan native`);
    console.log(`LULUS ${nama}: laporan sama dengan acuan native (${isi.length} byte)`);
  };
  let p = await buka();
  await klik(p, 783, 316, 2500);
  await cocok(p, 'data contoh');
  p = await buka();
  const [f] = await Promise.all([p.waitForEvent('filechooser', { timeout: 15000 }), klik(p, 180, 19)]);
  await f.setFiles(contoh);
  await p.waitForTimeout(2500);
  await foto(p, 'impor1');
  await klik(p, 541, 614, 1500);
  await foto(p, 'impor2');
  await klik(p, 541, 676, 2000);
  await klik(p, 258, 19, 2000);
  await foto(p, 'impor3');
  await cocok(p, 'berkas dipilih');
  if (galat.length) throw new Error('galat halaman: ' + galat.join(' | '));
  await b.close();
})().catch(e => { console.error('GAGAL', e.message); process.exit(1); });
