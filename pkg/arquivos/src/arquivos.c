static int is_ro(const char*p){ return (p[0]=='/'&&p[1]=='m'&&p[2]=='n'&&p[3]=='t'&&(!p[4]||p[4]=='/'))||(p[0]=='/'&&p[1]=='r'&&p[2]=='o'&&p[3]=='m'&&p[4]=='s'&&(!p[5]||p[5]=='/')); } // /mnt (pendrives) e /roms: somente leitura
static int in_trash_(const char*p);
static int cpath(char*o,const char*d,const char*n);
static void fm_load(Fm*f){ f->ne=0;f->sel=-1;f->top=0;f->st[0]=0;f->ren=0;f->arm=-1; static char buf[2048];
  for(int pass=0;pass<2;pass++){ long fd=S2(5,f->path,0x10000); if(fd<0){scpy(f->st,"nao foi possivel abrir",40);return;} long n;
    while((n=S3(220,fd,buf,sizeof buf))>0)for(int o=0;o<n;){ int rl=*(unsigned short*)(buf+o+16); char*nm=buf+o+19; u8 ty=buf[o+18]; o+=rl;
      if(nm[0]=='.'&&(!nm[1]||(nm[1]=='.'&&!nm[2])))continue; if(seq(nm,".lixeira")||seq(nm,".info"))continue; if(nm[0]=='.'&&!f->hid)continue; if((ty==4)!=(pass==0))continue;
      if(f->ne<FN){ long z=0; if(ty!=4){ char fp[96]; static u8 sb[96]; if(!cpath(fp,f->path,nm)&&S2(195,fp,sb)>=0)z=*(long*)(sb+44); } scpy(f->n[f->ne],nm,64);f->sz[f->ne]=z;f->d[f->ne++]=ty==4;} }
    S1(6,fd); } fm_sort(f->n,f->d,f->sz,f->ne,f->sortk); if(!f->ne&&seq(f->path,"/mnt"))scpy(f->st,"nenhum pendrive visto pela BIOS",40); else if(!f->ne&&in_trash_(f->path))scpy(f->st,"lixeira vazia",40); }
static void fm_go(Fm*f,const char*p){ char t[96]; scpy(t,p,96); scpy(f->prev,f->path,96); scpy(f->path,t,96); hist_push(&f->hs,f->prev,f->path); fm_load(f); }
static void fm_cd(Fm*f,const char*nm){ int l=slen(f->path); scpy(f->prev,f->path,96);
  if(seq(nm,"..")){ while(l>1&&f->path[l-1]!='/')l--; if(l>1)l--; f->path[l]=0; } else { if(l>1)f->path[l++]='/'; scpy(f->path+l,nm,96-l); } hist_push(&f->hs,f->prev,f->path); fm_load(f); }
static void fm_hist(Fm*f,int dir){ char t[96]; if(hist_step(&f->hs,dir,t)){ scpy(f->prev,f->path,96); scpy(f->path,t,96); fm_load(f); } else scpy(f->st,dir<0?"nada para voltar":"nada para avancar",40); }
static void fm_resort(Fm*f){ char sel[64]; sel[0]=0; if(f->sel>=0)scpy(sel,f->n[f->sel],64); fm_sort(f->n,f->d,f->sz,f->ne,f->sortk); f->sel=-1; for(int i=0;i<f->ne;i++)if(sel[0]&&seq(f->n[i],sel))f->sel=i; static const char*nm[]={"Nome","Tamanho","Tipo"}; scpy(f->st,"ordem: ",40); scat(f->st,nm[f->sortk],40); }
static void fm_ta(Fm*f,int ch){ long t=ms(); if(t-f->ta_t>1000)f->ta[0]=0; f->ta_t=t; int l=slen(f->ta); if(l<14){ f->ta[l]=ch; f->ta[l+1]=0; l++; }
  int k=ta_find(f->n,f->ne,l>1&&f->sel>=0?f->sel:f->sel+1,f->ta); if(k<0&&l>1){ f->ta[0]=ch; f->ta[1]=0; k=ta_find(f->n,f->ne,f->sel+1,f->ta); } if(k>=0)f->sel=k; scpy(f->st,"busca: ",40); scat(f->st,f->ta,40); }
static void fm_full(Fm*f,int k,char*o){ scpy(o,f->path,96); if(slen(o)>1)scat(o,"/",96); scat(o,f->n[k],96); }
static void ac_go(Fm*f,const char*p,int app);
static void fm_open(Fm*f,int k){ if(f->d[k]){fm_cd(f,f->n[k]);return;} static char t[96]; fm_full(f,k,t); ac_go(f,t,-1); }
// apaga arquivo ou pasta inteira: reabre a pasta a cada item, pois apagar muda as posicoes
static int rm_tree(const char*p,int depth){ long fd=S2(5,p,0); if(fd<0||depth>6)return -1; char buf[512]; long n=S3(220,fd,buf,sizeof buf);
  if(n<0){ S1(6,fd); return (int)S1(10,p); }
  while(n>0){ char c[96]; c[0]=0; for(int o=0;o<n;){ int rl=*(unsigned short*)(buf+o+16); char*nm=buf+o+19; o+=rl;
        if(nm[0]=='.'&&(!nm[1]||(nm[1]=='.'&&!nm[2])))continue; if(slen(p)+slen(nm)+2>96){S1(6,fd);return -1;} scpy(c,p,96); scat(c,"/",96); scat(c,nm,96); break; }
    if(!c[0]){ n=S3(220,fd,buf,sizeof buf); continue; }
    S1(6,fd); if(rm_tree(c,depth+1))return -1; fd=S2(5,p,0); if(fd<0)return -1; n=S3(220,fd,buf,sizeof buf); }
  S1(6,fd); return (int)S1(40,p); }
// lixeira: <home>/.lixeira (persiste no HOME); o caminho original de cada item fica em .lixeira/.info/<nome>
static char tdb[96];
static const char*tdir_(void){ scpy(tdb,home_(),96); scat(tdb,"/.lixeira",96); return tdb; }
static int pfx(const char*p,const char*d){ int l=slen(d); for(int i=0;i<l;i++)if(p[i]!=d[i])return 0; return p[l]=='/'||!p[l]; }
static int in_trash(const char*p){ return pfx(p,tdir_()); }
static int in_trash_(const char*p){ return in_trash(p); }
static void trash_mk(void){ char t[96]; S1(39,tdir_()); scpy(t,tdir_(),96); scat(t,"/.info",96); S1(39,t); }
static void fm_trash(Fm*f,const char*t);
static void info_path(char*o,const char*nm){ scpy(o,tdir_(),96); scat(o,"/.info/",96); scat(o,nm,96); }
// Excluir: em <home> manda para a lixeira; na lixeira ou fora do home apaga de vez (pede para repetir); /mnt e /roms sao somente leitura
static void fm_del(Fm*f){ if(f->sel<0)return; char t[96]; fm_full(f,f->sel,t);
  if(is_ro(t)){ scpy(f->st,"somente leitura (pendrive/roms)",40); return; }
  int tr=in_trash(t); if(!tr&&pfx(t,home_())){ fm_trash(f,t); return; }
  if((tr||f->d[f->sel])&&f->arm!=f->sel){ f->arm=f->sel; scpy(f->st,tr?"apagar de vez? repita Excluir":"apagar pasta e conteudo? repita Excluir",44); return; }
  int r=rm_tree(t,0); if(tr&&!r){ char inf[96]; info_path(inf,f->n[f->sel]); S1(10,inf); } int sv=(int)S0(36); fm_load(f); scpy(f->st,r?"falhou (sem permissao?)":sv<0?"excluido; NAO salvo no pendrive":"excluido",40); }
static void fm_mkdir(Fm*f){ char t[96],nm[16]; if(is_ro(f->path)){ scpy(f->st,"somente leitura",40); return; } for(int i=0;i<9;i++){ scpy(nm,"nova_pasta",16); if(i){char d[2]={'1'+i,0};scat(nm,d,16);} scpy(t,f->path,96); if(slen(t)>1)scat(t,"/",96); scat(t,nm,96);
    if(S1(39,t)>=0){ S0(36); fm_load(f); for(int k=0;k<f->ne;k++)if(seq(f->n[k],nm))f->sel=k; return; } } scpy(f->st,"mkdir falhou",40); }
// copiar / recortar / colar
static char clip[96]; static int clip_cut; static long paste_pid; static int paste_cut,paste_t0,paste_last; static long paste_tot; static char paste_dst[96]; static long ms(void);
static const char*bname(const char*p);
static void fm_clip(Fm*f,int cut){ if(f->sel<0)return; fm_full(f,f->sel,clip); clip_cut=cut; scpy(f->st,cut?"recortado":"copiado",40); }
static int cpath(char*o,const char*d,const char*n){ if(slen(d)+slen(n)+2>96)return -1; scpy(o,d,96); if(slen(o)>1)scat(o,"/",96); scat(o,n,96); return 0; }
static int exists(const char*p){ long fd=S2(5,p,0); if(fd<0)return 0; S1(6,fd); return 1; }
static int copy_tree(const char*s,const char*d,int depth){ long in=S2(5,s,0); if(in<0||depth>6)return -1;
  char buf[512]; long n=S3(220,in,buf,sizeof buf); int r=0;
  if(n<0){ long out=S3(5,d,0x241,0644); if(out<0)r=-1; else { if(S3(187,out,in,0)<0)r=-1; S1(6,out); } }
  else { if(S1(39,d)<0)r=-1; while(!r&&n>0){ for(int o=0;o<n&&!r;){ int rl=*(unsigned short*)(buf+o+16); char*nm=buf+o+19; o+=rl;
        if(nm[0]=='.'&&(!nm[1]||(nm[1]=='.'&&!nm[2])))continue; char a[96],b[96]; if(cpath(a,s,nm)||cpath(b,d,nm))r=-1; else r=copy_tree(a,b,depth+1); } n=S3(220,in,buf,sizeof buf); } }
  S1(6,in); return r; }
// nome livre em `dir`: nome, nome(2), nome(3)... mantendo a extensao
static int free_name(char*o,const char*dir,const char*nm){ if(cpath(o,dir,nm))return -1; int dot=slen(nm); for(int i=slen(nm)-1;i>0;i--)if(nm[i]=='.'){dot=i;break;}
  for(int k=2;exists(o);k++){ if(k>9)return -1; char t[96],s[4]={'(',(char)('0'+k),')',0}; if(slen(nm)>60)return -1; scpy(t,nm,dot+1); scat(t,s,96); scat(t,nm+dot,96); if(cpath(o,dir,t))return -1; } return 0; }
static void fm_paste(Fm*f){ if(paste_pid>0){scpy(f->st,"aguarde: ainda colando...",40);return;} if(!clip[0]){scpy(f->st,"nada para colar",40);return;} if(is_ro(f->path)){scpy(f->st,"destino somente leitura",40);return;} if(clip_cut&&is_ro(clip)){scpy(f->st,"origem somente leitura: use Copiar",40);return;} char d[96]; const char*nm=bname(clip); int l=slen(clip),in=1; for(int i=0;i<l;i++)if(f->path[i]!=clip[i]){in=0;break;}
  if(in&&(f->path[l]=='/'||!f->path[l])){scpy(f->st,"destino dentro da propria pasta",40);return;}
  if(clip_cut){ char same[96]; if(!cpath(same,f->path,nm)&&seq(same,clip)){scpy(f->st,"ja esta aqui",40);return;} }
  int r=free_name(d,f->path,nm); if(r){scpy(f->st,"falhou ao colar",40);return;}
  // copia/move + gravacao no pendrive rodam num processo filho: a interface nao congela (fm_paste_done reaproveita o resultado)
  long pid=S0(2);
  if(pid==0){ int rr=clip_cut?(int)S2(38,clip,d):copy_tree(clip,d,0); int sv=(int)S0(36); S1(1,rr?1:sv<0?2:0); }
  if(pid>0){ paste_pid=pid; paste_cut=clip_cut; paste_tot=0; { long in=S2(5,clip,0); if(in>=0){ long t=S3(19,in,0,2); S1(6,in); if(t>0)paste_tot=t; } } scpy(paste_dst,d,96); paste_t0=paste_last=(int)ms(); scpy(f->st,"colando... (pode continuar usando o sistema)",40); return; }
  r=clip_cut?(int)S2(38,clip,d):copy_tree(clip,d,0); if(!r&&clip_cut)clip[0]=0; // sem fork: faz aqui mesmo
  int sv=(int)S0(36); fm_load(f); scpy(f->st,r?"falhou ao colar":sv<0?"colado; NAO salvo no pendrive":"colado",40); }
static void fm_paste_tick(void){ int t=(int)ms(); if(t-paste_last<500||!paste_tot)return; paste_last=t;
  long fd=S2(5,paste_dst,0); if(fd<0)return; long dn=S3(19,fd,0,2); S1(6,fd); if(dn<0)return; if(dn>paste_tot)dn=paste_tot;
  int el=t-paste_t0; if(el<1)el=1; long kbs=dn/1024*1000/el; char s[44],n[12]; scpy(s,"colando ",44); scat(s,utoa((u32)(dn*100/paste_tot),n),44); scat(s,"%  ",44);
  scat(s,utoa((u32)(kbs*10/1024/10),n),44); scat(s,".",44); scat(s,utoa((u32)(kbs*10/1024%10),n),44); scat(s," MB/s",44);
  for(int i=0;i<MAXW;i++)if(ws[i].used&&ws[i].type==T_FILES){ scpy(fm[ws[i].ti].st,s,40); wdamage(i); } }
static void fm_paste_done(int c){ if(paste_cut&&c!=1)clip[0]=0; paste_pid=0;
  for(int i=0;i<MAXW;i++)if(ws[i].used&&ws[i].type==T_FILES){ Fm*f=&fm[ws[i].ti]; fm_load(f); scpy(f->st,c==1?"falhou ao colar":c==2?"colado; NAO salvo no pendrive":"colado",40); wdamage(i); } }
static void fm_trash(Fm*f,const char*t){ if(seq(t,home_())){ scpy(f->st,"nao da para excluir o Home",40); return; }
  trash_mk(); char td[96],o[96],inf[96]; scpy(td,tdir_(),96);
  if(free_name(o,td,bname(t))){ scpy(f->st,"lixeira com nomes repetidos: esvazie",40); return; }
  if(S2(38,t,o)){ scpy(f->st,"falhou ao mover (permissao?)",40); return; }
  info_path(inf,bname(o)); long fd=S3(5,inf,0x241,0644); if(fd>=0){ S3(4,fd,t,slen(t)); S1(6,fd); }
  int sv=(int)S0(36); fm_load(f); scpy(f->st,sv<0?"na lixeira; NAO salvo no pendrive":"movido para a lixeira",40); }
static void fm_restore(Fm*f){ if(f->sel<0)return; char t[96]; fm_full(f,f->sel,t); if(!in_trash(t)||seq(t,tdir_())){ scpy(f->st,"so na lixeira",40); return; }
  char inf[96],orig[96],dir[96],d[96]; info_path(inf,f->n[f->sel]); orig[0]=0;
  long fd=S2(5,inf,0); if(fd>=0){ long n=S3(3,fd,orig,95); S1(6,fd); orig[n>0?n:0]=0; }
  if(!orig[0]){ scpy(orig,home_(),96); scat(orig,"/",96); scat(orig,f->n[f->sel],96); }
  scpy(dir,orig,96); int l=slen(dir); while(l>1&&dir[l-1]!='/')l--; if(l>1)l--; dir[l]=0; if(!exists(dir))scpy(dir,home_(),96); // pasta de origem sumiu: volta para o Home
  if(free_name(d,dir,bname(orig))||S2(38,t,d)){ scpy(f->st,"falhou ao restaurar",40); return; }
  S1(10,inf); int sv=(int)S0(36); fm_load(f); scpy(f->st,sv<0?"restaurado; NAO salvo no pendrive":"restaurado",40); }
static void fm_empty(Fm*f){ char td[96]; scpy(td,tdir_(),96); if(!exists(td)){ scpy(f->st,"lixeira ja esta vazia",40); return; }
  if(f->arm!=-3){ f->arm=-3; scpy(f->st,"esvaziar lixeira? repita o comando",40); return; }
  f->arm=-1; int r=rm_tree(td,0); trash_mk(); int sv=(int)S0(36); fm_load(f); scpy(f->st,r?"falhou ao esvaziar":sv<0?"vazia; NAO salvo no pendrive":"lixeira esvaziada",40); }
static void fm_ren_show(Fm*f){ scpy(f->st,"nome: ",40); int l=slen(f->rn); scat(f->st,f->rn+(l>30?l-30:0),40); scat(f->st,"_",40); }
static void fm_ren(Fm*f){ if(f->sel<0)return; if(is_ro(f->path)){ scpy(f->st,"somente leitura",40); return; } scpy(f->old,f->n[f->sel],64); scpy(f->rn,f->old,64); f->ren=1; fm_ren_show(f); }
static void fm_ren_key(Fm*f,int code){ int l=slen(f->rn),ch=kchar(code);
  if(code==1){ f->ren=0; f->st[0]=0; return; }
  if(code==14){ if(l)f->rn[l-1]=0; fm_ren_show(f); return; }
  if(code!=28){ if(ch>=32&&ch<127&&ch!='/'&&l<62){ f->rn[l]=ch; f->rn[l+1]=0; } fm_ren_show(f); return; }
  f->ren=0; if(seq(f->rn,f->old)){f->st[0]=0;return;} char a[96],b[96];
  if(!l||seq(f->rn,".")||seq(f->rn,"..")||cpath(a,f->path,f->old)||cpath(b,f->path,f->rn)){scpy(f->st,"nome invalido",40);return;}
  if(exists(b)){scpy(f->st,"ja existe esse nome",40);return;}
  int r=(int)S2(38,a,b); int sv=(int)S0(36); fm_load(f); scpy(f->st,r?"falhou ao renomear":sv<0?"renomeado; NAO salvo no pendrive":"renomeado",40); }
static void fm_menu(int a){ Win*w=&ws[mwin]; if(!w->used||w->type!=T_FILES)return; Fm*f=&fm[w->ti];
  if(a==150){ if(f->sel>=0)fm_open(f,f->sel); } else if(a==151)fm_clip(f,0); else if(a==152)fm_clip(f,1); else if(a==153)fm_paste(f); else if(a==154)fm_del(f); else if(a==156)fm_ren(f); else if(a==157)fm_restore(f); else if(a==158)fm_empty(f); else fm_mkdir(f);
  wdamage(mwin); }
static void dfiles(Win*w,int cx,int cy,int cw,int ch){ Fm*f=&fm[w->ti]; int rows=(ch-48)/20; if(f->top>f->ne-rows)f->top=f->ne-rows; if(f->top<0)f->top=0;
  fill(cx,cy,cw,ch,0x1c2530); fill(cx,cy,cw,28,0x2b313a); static const u8 tb[]={IC_BACK,IC_UP,IC_HOME,IC_NEWDIR,IC_DEL}; for(int i=0;i<5;i++)icon(cx+8+i*28,cy+6,tb[i]);
  fill(cx+148,cy+4,cw-154,20,0x101418); box(cx+148,cy+4,cw-154,20,0x4a5160); char p[64]; scpy(p,f->path,(cw-166)/8<64?(cw-166)/8:64); text(cx+154,cy+6,p,0xffffff,-1,1);
  fill(cx,cy+28,120,ch-46,0x232a35); static const char*sn[]={"Home","Sistema","Tmp","Pendrives","Lixeira"}; static const u8 si[]={IC_HOME,IC_DESK,IC_FILES,IC_DISK,IC_DEL};
  for(int i=0;i<5;i++){ icon(cx+8,cy+34+i*24,si[i]); text(cx+30,cy+34+i*24,sn[i],0xd0d8e0,-1,1); }
  for(int r=0;r<rows&&f->top+r<f->ne;r++){ int k=f->top+r,y=cy+30+r*20; if(k==f->sel)fill(cx+122,y,cw-122,20,acc); icon(cx+128,y+2,f->d[k]?IC_FILES:IC_FILE); char nt[64]; tfit(nt,f->n[k],cw-122-30-84,64); text(cx+150,y+2,nt,0xffffff,-1,1);
    if(!f->d[k]){ char zb[12]; fm_fmt(f->sz[k],zb); text(cx+cw-12-txw(zb),y+2,zb,k==f->sel?0xffffff:0x9fb0c0,-1,1); } }   // coluna Tamanho (a direita)
  if(f->ne>rows&&rows>0){ int th=rows*20,bh=th*rows/f->ne; if(bh<14)bh=14; int by=cy+30+(th-bh)*f->top/(f->ne-rows); fill(cx+cw-5,cy+30,4,th,0x2b313a); fill(cx+cw-5,by,4,bh,0x6b7686); }   // barra de rolagem
  fill(cx,cy+ch-18,cw,18,0x262a31); char s[44],t[12]; if(f->st[0])scpy(s,f->st,44); else if(f->sel>=0){ scpy(s,f->n[f->sel],30); if(!f->d[f->sel]){ char zb[12]; fm_fmt(f->sz[f->sel],zb); scat(s,"  ",44); scat(s,zb,44); } } else { scpy(s,utoa(f->ne,t),44); scat(s," itens",44); if(f->hid)scat(s," (com ocultos)",44); } text(cx+6,cy+ch-17,s,0xb0c0d0,-1,1); }
