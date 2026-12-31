// Uji HTML di Chromium: node web/uji.js dist/Nugget-Wolf-<versi>.html [folder gambar]
// Angka laporan dari HTML harus sama byte demi byte dengan acuan mesin native, lewat data contoh dan lewat berkas yang dipilih.
const { chromium } = require('playwright');
const fs = require('fs'), path = require('path');
const akar = path.join(__dirname, '..');
const baca = n => fs.readFileSync(path.join(akar, 'nw-core/tests', n), 'utf8').replace(/\r\n/g, '\n');
const [acuan, acuanSim] = [baca('acuan_ringkasan.csv'), baca('acuan_simulasi.csv')];
const [html, gambar] = [path.resolve(process.argv[2]), process.argv[3]];
const lambat = +process.env.NW_LAMBAT || 1; // memperlambat CPU, meniru server CI
const contoh = ['komposit.csv', 'block_model.csv', 'VN_01.obj', 'VN_02.obj', 'parameter.nwolf.json'].map(n => path.join(akar, 'contoh', n));

(async () => {
  const b = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  const galat = [];
  // Tunggu layar berubah dari `lama`, lalu diam; bukan waktu tetap, supaya mesin lambat pun lulus.
  const tenang = async (p, lama, detik = 20) => {
    const batas = Date.now() + detik * 1000;
    let kini = await p.screenshot();
    while (lama && kini.equals(lama) && Date.now() < batas) { await p.waitForTimeout(150); kini = await p.screenshot(); }
    for (let sama = 0; sama < 2 && Date.now() < batas;) {
      await p.waitForTimeout(200);
      const b = await p.screenshot();
      sama = b.equals(kini) ? sama + 1 : 0;
      kini = b;
    }
    return kini;
  };
  const buka = async () => {
    const p = await b.newPage({ viewport: { width: 1440, height: 880 } });
    p.on('pageerror', e => galat.push(e.message));
    p.on('console', m => m.type() === 'error' && galat.push(m.text()));
    if (lambat > 1) await (await p.context().newCDPSession(p)).send('Emulation.setCPUThrottlingRate', { rate: lambat });
    await p.goto('file://' + html);
    await p.waitForFunction(() => !document.getElementById('muat'), null, { timeout: 40000 });
    await tenang(p);
    return p;
  };
  const klik = async (p, x, y, detik) => { await p.mouse.move(x, y); const lama = await tenang(p); await p.mouse.click(x, y); await tenang(p, lama, detik); };
  const foto = (p, n) => gambar && p.screenshot({ path: path.join(gambar, n + '.png') });
  const cocok = async (p, nama, y = 51, acu = acuan) => {
    await klik(p, 403, 19);
    await foto(p, 'laporan ' + nama);
    const [d] = await Promise.all([p.waitForEvent('download', { timeout: 30000 }), klik(p, 475, y)]);
    const isi = fs.readFileSync(await d.path(), 'utf8').replace(/\r\n/g, '\n');
    if (isi !== acu) throw new Error(`${nama}: laporan HTML berbeda dari acuan native`);
    console.log(`LULUS ${nama}: laporan sama dengan acuan native (${isi.length} byte)`);
  };
  let p = await buka();
  await klik(p, 488, 496);
  await cocok(p, 'data contoh');
  // kelompok Laporan membuka tab Section, lalu laporan PDF-nya
  await klik(p, 60, 428);
  await foto(p, 'section');
  const [pdf] = await Promise.all([p.waitForEvent('download', { timeout: 60000 }), klik(p, 517, 170)]);
  const isiPdf = fs.readFileSync(await pdf.path(), 'latin1');
  const halaman = +(isiPdf.match(/\/Count (\d+)/) || [])[1];
  if (!isiPdf.startsWith('%PDF-') || !(halaman >= 7)) throw new Error('laporan PDF tidak sah');
  console.log(`LULUS laporan PDF: ${halaman} halaman`);
  // kriging dengan setel otomatis, lalu simulasi; bilah kemajuan bergerak terus, jadi layar diam = selesai
  await klik(p, 60, 164);
  await klik(p, 60, 262);
  // tombolnya di bawah isian tiga pass: panel digulir sampai habis
  await p.mouse.move(1260, 600);
  await p.mouse.wheel(0, 3000);
  await klik(p, 1175, 639, 120);
  await foto(p, 'kriging');
  await klik(p, 60, 395);
  await foto(p, 'grade-tonase');
  // UC dan LUC dari kriging yang sama; laporan utamanya tidak berubah
  await klik(p, 60, 262);
  await klik(p, 330, 203, 120);
  await foto(p, 'luc');
  await klik(p, 60, 294);
  await klik(p, 1185, 350, 600);
  await foto(p, 'simulasi');
  await cocok(p, 'kriging dan simulasi', 109, acuanSim);
  p = await buka();
  const [f] = await Promise.all([p.waitForEvent('filechooser', { timeout: 30000 }), klik(p, 180, 19)]);
  const kosong = await tenang(p);
  await f.setFiles(contoh);
  await tenang(p, kosong);
  await foto(p, 'impor1');
  await klik(p, 541, 645);
  await foto(p, 'impor2');
  await klik(p, 541, 691);
  await klik(p, 258, 19);
  await foto(p, 'impor3');
  await cocok(p, 'berkas dipilih');
  if (galat.length) throw new Error('galat halaman: ' + galat.join(' | '));
  await b.close();
})().catch(e => { console.error('GAGAL', e.message); process.exit(1); });
