// A stand-in for a chat app built on Chromium: its own title bar, a ProseMirror message box, Ctrl+K of its own.
const { app, BrowserWindow } = require('electron'), http = require('http');
const opts = JSON.parse(process.argv[process.argv.length - 1]);
let ctrlk = 0;
app.whenReady().then(() => {
  const w = new BrowserWindow({ width: 1000, height: 640, x: 120, y: 60, backgroundColor: '#212121', webPreferences: { nodeIntegration: true, contextIsolation: false }, ...opts });
  w.setMenu(null); w.loadFile('index.html');
  w.webContents.on('before-input-event', (_, i) => { if (i.type === 'keyDown' && i.control && i.code === 'KeyK') ctrlk++; });
  http.createServer(async (q, r) => {
    const u = new URL(q.url, 'http://x'), c = u.searchParams.get('c');
    try {
      let v = u.pathname === '/js' ? await w.webContents.executeJavaScript(c) : u.pathname === '/win' ? eval(c) : u.pathname === '/k' ? ctrlk : w.getNativeWindowHandle().readUInt32LE(0);
      r.end(JSON.stringify(v === undefined ? null : v));
    } catch (e) { r.end(JSON.stringify('ERR ' + e)); }
  }).listen(8899, '127.0.0.1');
});
