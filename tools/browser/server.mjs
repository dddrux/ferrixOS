// Console HTML5 local. O VNC do QEMU fica num socket privado, sem porta TCP.
import { spawn } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { createServer } from 'node:http';
import { createConnection } from 'node:net';
import { mkdtempSync, readFile, rmSync, statSync } from 'node:fs';
import { WebSocketServer, createWebSocketStream } from 'ws';

const image = process.argv[2];
if (!image || !statSync(image).isFile()) throw Error('Informe uma imagem regular');
const dir = mkdtempSync('/tmp/ferrix-web-');
const socket = dir + '/vnc';
const token = randomBytes(24).toString('hex');
const vm = spawn('qemu-system-i386', ['-m','128','-device','VGA,edid=on,xres=1024,yres=600','-drive',
    'format=raw,snapshot=on,file=' + image.replaceAll(',',',,'),
    '-nic','user,model=e1000','-vnc','unix:' + socket], {stdio:'inherit'});
const wss = new WebSocketServer({noServer:true});
let origin;
const server = createServer((req,res) => {
    const url = req.url;
    const asset = /^\/(core|vendor)\/[a-zA-Z0-9_./-]+\.js$/.test(url) && !url.includes('..');
    if (req.headers.host !== serverHost() || (!asset && url !== '/')) {
        res.writeHead(404).end(); return;
    }
    const file = asset ? './node_modules/@novnc/novnc' + url : './index.html';
    readFile(new URL(file,import.meta.url),(err,data) => {
        if (err) { res.writeHead(404).end(); return; }
        res.writeHead(200,{'Content-Type':asset?'text/javascript':'text/html; charset=utf-8',
            'X-Frame-Options':'DENY','Cache-Control':'no-store'}).end(data);
    });
});
function serverHost() { return '127.0.0.1:' + server.address().port; }
server.on('upgrade',(req,client,head) => {
    if (req.headers.origin !== origin || req.headers.host !== serverHost() ||
        req.url !== '/' + token) return client.destroy();
    wss.handleUpgrade(req,client,head,ws => {
        const vnc = createConnection(socket);
        const stream = createWebSocketStream(ws);
        stream.on('error',()=>vnc.destroy()).on('close',()=>vnc.destroy());
        vnc.on('error',()=>stream.destroy()).on('close',()=>stream.destroy());
        stream.pipe(vnc).pipe(stream);
    });
});
server.listen(0,'127.0.0.1',()=>{
    origin = 'http://' + serverHost();
    console.log('Abra ' + origin + '/#' + token + ' (sessão temporária, Ctrl+C para sair)');
});
for (const sig of ['SIGINT','SIGTERM']) process.on(sig,()=>vm.kill());
vm.on('error',console.error);
vm.on('close',code=>{
    for (const ws of wss.clients) ws.terminate();
    server.close();
    rmSync(dir,{recursive:true,force:true});
    process.exitCode = code ?? 1;
});
