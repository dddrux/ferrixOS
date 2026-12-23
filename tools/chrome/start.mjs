// O arquivo compartilhado pertence apenas a esta VM. Sem servidor HTTP ou CDP em porta TCP.
import { chromium } from 'playwright-core';
import { PNG } from 'pngjs';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { setTimeout as sleep } from 'node:timers/promises';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const exe = [process.env.CHROME_BIN,'/usr/bin/google-chrome-stable','/usr/bin/google-chrome',
    '/usr/bin/chromium', path.join(os.homedir(),'.cache/ferrix-chrome/opt/google/chrome/chrome')]
    .find(p => p && fs.existsSync(p));
if (!exe) throw Error('Defina CHROME_BIN com o caminho do Chrome. Veja docs/patches/117-chrome.md');
const demo = 'https://demo.ferrix.invalid/';
const viewport = { width: 640, height: 352 };
const test = process.env.FERRIX_MONITOR;
const dir = fs.mkdtempSync(path.join(os.tmpdir(),'ferrix-chrome-'));
const file = path.join(dir,'frame');
const fd = fs.openSync(file,'wx+',0o600);
fs.ftruncateSync(fd,1<<20);
function put(pos,data) {
    if(fs.writeSync(fd,data,0,data.length,pos)!==data.length) throw Error('escrita incompleta');
}
function get(pos,n) {
    const b=Buffer.alloc(n);
    if(fs.readSync(fd,b,0,n,pos)!==n) throw Error('leitura incompleta');
    return b;
}
function word(pos,value) {
    const b=Buffer.alloc(4); b.writeUInt32LE(value); put(pos,b);
}
function https(raw) {
    try {
        const u=new URL(raw);
        return u.protocol==='https:' && !u.username && !u.password && u.href.length<=512;
    } catch {return false}
}
let vm,browser;
try {
    browser=await chromium.launch({executablePath:exe,chromiumSandbox:true,headless:true});
    const ctx=await browser.newContext({viewport,acceptDownloads:false,serviceWorkers:'block',
        ignoreHTTPSErrors:false,locale:'pt-BR'});
    const page=await ctx.newPage();
    page.setDefaultTimeout(8500);
    page.on('dialog',d=>d.dismiss().catch(()=>{}));
    ctx.on('page',p=>{if(p!==page)p.close().catch(()=>{})});
    await ctx.route('**/*',async r=>{
        const url=r.request().url();
        if(url===demo)return r.fulfill({body:fs.readFileSync(new URL('demo.html',import.meta.url)),contentType:'text/html; charset=utf-8'});
        return https(url)?r.continue():r.abort();
    });
    async function action(msg) {
        const text=msg.subarray(1).toString('ascii');
        const opts={waitUntil:'domcontentloaded'};
        switch(msg[0]){
        case 1:
            if(!https(text))throw Error('URL');
            await page.goto(text,opts); break;
        case 2:
            if(msg.length!==5)throw Error('clique');
            await page.mouse.click(msg.readUInt16LE(1),msg.readUInt16LE(3));break;
        case 3: await page.mouse.wheel(0,text==='u'?-265:265);break;
        case 4: break;
        case 5: await page.goBack(opts);break;
        case 6: await page.goForward(opts);break;
        case 7: {
            if(msg.length>65)throw Error('teclas');
            for(const k of msg.subarray(1)){
            if(k>=32&&k<=126)await page.keyboard.type(String.fromCharCode(k));
            else if([8,9,10,27].includes(k))await page.keyboard.press(({8:'Backspace',9:'Tab',10:'Enter',27:'Escape'})[k]);
            else throw Error('tecla');
            }
            break;
        }
        default: throw Error('acao');
        }
        await sleep(msg[0]===1?300:90);
        const before=page.url();
        const img=PNG.sync.read(await page.screenshot({type:'png',timeout:4000}));
        const url=page.url();
        if(before!==url||!https(url)||img.width!==640||img.height!==352)throw Error('quadro');
        for(let i=0;i<img.data.length;i+=4){
            const red=img.data[i];img.data[i]=img.data[i+2];img.data[i+2]=red;img.data[i+3]=0;
        }
        put(4096,img.data);
        const address=Buffer.from(url);
        if(address.length>512)throw Error('endereco');
        put(1024,address);word(16,address.length);
        if(test)console.log('quadro',msg[0],new URL(url).hostname,url===demo?await page.locator('output').first().textContent({timeout:150}):'');
    }
    word(0,0x31575846);
    vm=spawn('qemu-system-i386',['-m','128','-drive','file=out/chrome/ferrix-live.img,format=raw,snapshot=on',
        '-device','VGA,edid=on,xres=1024,yres=600','-nic','user,model=e1000',
        '-object','memory-backend-file,id=web,size=1M,share=on,mem-path='+file,
        '-device','ivshmem-plain,memdev=web',
        ...(test?['-display','none','-monitor','unix:'+test+',server=on,wait=off']:['-display','gtk,zoom-to-fit=on'])],
        {stdio:'inherit',env:{...process.env,GIO_USE_VFS:'local'}});
    const ended=once(vm,'exit');
    ended.catch(()=>{});
    for (const sig of ['SIGTERM','SIGINT'])process.once(sig,()=>vm.kill());
    console.log('Ferrix Web | Ctrl+Alt+B | Ctrl+G | example.com');
    while(vm.pid && vm.exitCode===null && vm.signalCode===null){
        await sleep(25);
        const h=get(4,12), seq=h.readUInt32LE(), size=h.readUInt32LE(8);
        if(seq===h.readUInt32LE(4))continue;
        word(16,0);
        try{if(size>0 && size<=513)await action(get(64,size))}
        catch(e){console.warn('Chrome: falha ao abrir ou atualizar a pagina',test?e.message.split('\n')[0]:'')}
        word(8,seq);
    }
    const [code]=await ended;
    if(code)process.exitCode=code;
} finally {
    vm?.kill();
    await browser?.close();
    fs.closeSync(fd);
    fs.rmSync(dir,{recursive:true,force:true});
}
