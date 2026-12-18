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
static void fm_nav(Fm*f,int a);
static void fm_menu(int a){ Win*w=&ws[mwin]; if(!w->used||w->type!=T_FILES)return; Fm*f=&fm[w->ti];
  if(a==150){ if(f->sel>=0)fm_open(f,f->sel); } else if(a==151)fm_clip(f,0); else if(a==152)fm_clip(f,1); else if(a==153)fm_paste(f); else if(a==154)fm_del(f); else if(a==156)fm_ren(f); else if(a==157)fm_restore(f); else if(a==158)fm_empty(f); else if(a==181){ close_win(mwin); damage(0,0,W,H); return; } else if(a>=182)fm_nav(f,a); else fm_mkdir(f);
  wdamage(mwin); }
// ================= Rnemo: layout estilo Nemo (menus, barra de ferramentas com migalhas, sidebar, grade/lista, status) =================
// Coordenadas relativas ao client (cx,cy). Cores escuras da tabela th(): viram o tema claro sozinhas.
#define FM_MB 22              // barra de menus
#define FM_TB 36              // barra de ferramentas
#define FM_TOP (FM_MB+FM_TB)  // onde comecam sidebar e itens
#define FM_SB 22              // barra de status
#define FM_SW 170             // largura da sidebar
#define FM_BAR 0x2d343f
#define FM_SID 0x1e232b
#define FM_BG  0x252a33
#define FM_LN  0x434c5a
#define FM_HOV 0x3a424f
static void open_menu_w(const MI*it,int x,int y);
static const MI fm_m0[]={{"Abrir",IC_FILES,150,0},{"Nova pasta  Ctrl+N",IC_NEWDIR,155,0},{"Renomear    F2",IC_FILE,156,0},{"Excluir",IC_DEL,154,0},{"-",0,0,0},{"Fechar janela",IC_EXIT,181,0},{0}};
static const MI fm_m1[]={{"Copiar   Ctrl+C",IC_FILE,151,0},{"Recortar Ctrl+X",IC_FILE,152,0},{"Colar    Ctrl+V",IC_NEWDIR,153,0},{"-",0,0,0},{"Restaurar (lixeira)",IC_UP,157,0},{"Esvaziar lixeira",IC_DEL,158,0},{0}};
static const MI fm_m2[]={{"Icones    Ctrl+1",IC_FILES,188,0},{"Lista     Ctrl+2",IC_FILE,189,0},{"-",0,0,0},{"Ordenar por nome",IC_NEXT,190,0},{"Ordenar por tamanho",IC_NEXT,191,0},{"Ordenar por tipo",IC_NEXT,192,0},{"-",0,0,0},{"Mostrar ocultos  Ctrl+H",IC_FILE,193,0},{"Recarregar  F5",IC_NEXT,194,0},{0}};
static const MI fm_m3[]={{"Voltar       Alt+Esq",IC_BACK,182,0},{"Avancar      Alt+Dir",IC_NEXT,183,0},{"Pasta acima  Backspace",IC_UP,184,0},{"-",0,0,0},{"Pasta pessoal",IC_HOME,185,0},{"Sistema de arquivos",IC_DISK,186,0},{"Lixeira",IC_DEL,187,0},{0}};
static const MI*const fm_mn[4]={fm_m0,fm_m1,fm_m2,fm_m3}; static const char*const fm_mt[4]={"Arquivo","Editar","Ver","Ir"};
// sidebar: 0 e 10 sao cabecalhos de secao; os demais navegam. 2..7 sao pastas do home (criadas ao 1o clique, se faltarem)
#define FM_NPL 13
static const char*const fm_pn[FM_NPL]={"Meu computador","Pasta pessoal","Area de trabalho","Documentos","Musica","Imagens","Videos","Downloads","Sistema de arquivos","Lixeira","Dispositivos","Pendrives","Temporario"};
static const u8 fm_pi[FM_NPL]={0,IC_HOME,IC_DESK,IC_FILES,IC_FILES,IC_FILES,IC_FILES,IC_DOWN,IC_DISK,IC_DEL,0,IC_DISK,IC_FILES};
static const char*const fm_pd[8]={0,0,"Desktop","Documents","Music","Pictures","Videos","Downloads"};
static int fm_place(int i,char*o){ if(i==1){ scpy(o,home_(),96); return 1; } if(i>=2&&i<=7)return !cpath(o,home_(),fm_pd[i]);
  if(i==8){ scpy(o,"/",96); return 1; } if(i==9){ scpy(o,tdir_(),96); return 1; } if(i==11){ scpy(o,"/mnt",96); return 1; } if(i==12){ scpy(o,"/tmp",96); return 1; } return 0; }
static void fm_gop(Fm*f,int i){ char p[96]; if(!fm_place(i,p))return;
  if(i==9)trash_mk(); else if(i>=2&&i<=7&&!exists(p)){ if(S1(39,p)<0){ scpy(f->st,"nao deu para criar a pasta",40); return; } S0(36); }
  fm_go(f,p); }
static void fm_nav(Fm*f,int a){   // acoes 182..194 dos menus Ir e Ver
  if(a==182)fm_hist(f,-1); else if(a==183)fm_hist(f,1); else if(a==184)fm_cd(f,".."); else if(a==185)fm_gop(f,1); else if(a==186)fm_gop(f,8); else if(a==187)fm_gop(f,9);
  else if(a==188||a==189)f->view=a-188; else if(a>=190&&a<=192){ f->sortk=a-190; fm_resort(f); }
  else if(a==193){ f->hid=!f->hid; fm_load(f); scpy(f->st,f->hid?"mostrando ocultos":"ocultos escondidos",40); } else if(a==194)fm_load(f); }
static void fm_geo(Fm*f,int cw,int ch){ int ah=ch-FM_TOP-FM_SB;   // colunas e linhas visiveis; usado por desenho, clique, roda e teclas
  if(f->view){ f->cols=1; f->vr=(ah-22-4)/22; } else { f->cols=fm_cols(cw-FM_SW); f->vr=(ah-4)/FM_CH; } if(f->vr<1)f->vr=1; f->top=fm_clamp(f->top,f->ne,f->cols,f->vr); }
static void fm_wheel(Fm*f,int v){ int c=f->cols<1?1:f->cols,r=f->vr<1?1:f->vr; f->top=fm_clamp(f->top-v*(c>1?c:3),f->ne,c,r); }
static void fm_follow_sel(Fm*f){ int c=f->cols<1?1:f->cols,r=f->vr<1?1:f->vr; f->top=fm_clamp(fm_follow(f->top,f->sel,c,r),f->ne,c,r); }
// item sob (x,y) do client: indice, -1 area vazia, -2 fora da area de itens (inclui o cabecalho da lista)
static int fm_hit(Fm*f,int x,int y,int cw,int ch){ if(x<FM_SW||x>=cw||y<FM_TOP||y>=ch-FM_SB)return -2; fm_geo(f,cw,ch); y-=FM_TOP; x-=FM_SW;
  if(f->view){ if(y<22)return -2; return fm_cellidx(f->top,1,f->ne,f->vr,x,y-22,cw-FM_SW,22); } return fm_cellidx(f->top,f->cols,f->ne,f->vr,x,y,FM_CW,FM_CH); }
// migalhas do caminho: segmento i ocupa cr_x[i]..+cr_w[i]; mostra do cr_a ao ultimo (corta pela esquerda se nao cabe)
static int cr_s[24],cr_e[24],cr_p[24],cr_x[24],cr_w[24],cr_a,cr_n;
static void fm_crumb_lab(Fm*f,int i,char*t){ int l=cr_e[i]-cr_s[i]; if(l>40)l=40; if(!i){ scpy(t,"/",4); return; } for(int k=0;k<l;k++)t[k]=f->path[cr_s[i]+k]; t[l]=0; }
static void fm_crumbs(Fm*f,int x0,int maxw){ cr_n=fm_split(f->path,cr_s,cr_e,cr_p,24); char t[44];
  for(int i=0;i<cr_n;i++){ fm_crumb_lab(f,i,t); cr_w[i]=txw(t)+14; }
  int tot=0; cr_a=cr_n; while(cr_a>0&&tot+cr_w[cr_a-1]<=maxw){ tot+=cr_w[cr_a-1]; cr_a--; } if(cr_a>=cr_n)cr_a=cr_n-1;
  int x=x0; for(int i=cr_a;i<cr_n;i++){ cr_x[i]=x; x+=cr_w[i]; } }
static void fm_click(int wi,Fm*f,int x,int y,int cw,int ch){
  if(y<FM_MB){ int px=6; for(int i=0;i<4;i++){ int tw=txw(fm_mt[i])+16; if(x>=px&&x<px+tw){ mwin=wi; open_menu_w(fm_mn[i],ws[wi].x+2+px,ws[wi].y+TH+FM_MB); return; } px+=tw; } return; }
  if(y<FM_TOP){
    if(x>=6&&x<126){ int b=(x-6)/30; if(b==0)fm_hist(f,-1); else if(b==1)fm_hist(f,1); else if(b==2)fm_cd(f,".."); else fm_gop(f,1); return; }
    if(x>=cw-64&&x<cw-6){ f->view=x>=cw-34; return; }
    if(x>=126&&x<cw-70){ fm_crumbs(f,128,cw-200); for(int i=cr_a;i<cr_n;i++)if(x>=cr_x[i]&&x<cr_x[i]+cr_w[i]){ char p[96]; int l=cr_p[i]; for(int k=0;k<l;k++)p[k]=f->path[k]; p[l]=0; fm_go(f,p); return; } }
    return; }
  if(y>=ch-FM_SB)return;
  if(x<FM_SW){ int i=(y-FM_TOP-6)/22; if(y>=FM_TOP+6&&i<FM_NPL)fm_gop(f,i); return; }
  if(f->view&&y<FM_TOP+22){ int sx=cw-96-86; f->sortk=x<sx?0:x<cw-96?1:2; fm_resort(f); return; }
  int k=fm_hit(f,x,y,cw,ch); if(k<0){ f->sel=-1; return; }
  long t=ms(); if(k==f->sel&&t-f->last<500){ f->last=0; fm_open(f,k); } else { f->sel=k; f->last=t; f->st[0]=0; } }
// ---- desenho ----
static void ftx(int x,int y,const char*s,u32 fg,u32 bg){ lf=bg; text(x,y,s,fg,-1,1); }   // texto sobre fundo conhecido (contraste no tema claro)
static void fm_bigdir(int x,int y){ rbox(x+1,y+3,20,10,0x5f8bd0); rbox(x,y+8,48,31,0x5f8bd0); rbox(x,y+14,48,26,0x86aee8); fill(x+2,y+15,44,1,0xa9c7f2); fill(x+1,y+38,46,2,0x6f9bdc); }
static void fm_bigfile(int x,int y,u32 bg,const char*ext){ int px=x+9; fill(px,y,30,40,0x8a94a4); fill(px+1,y+1,28,38,0xf4f6fa);
  for(int r=0;r<9;r++){ fill(px+30-(9-r),y+r,9-r,1,bg); if(r)fill(px+21,y+r,r,1,0xd3d9e3); fill(px+21+r,y+r,1,1,0x8a94a4); }   // canto dobrado
  if(ext[0]){ char e[6],t[8]; int i=0; for(;ext[i]&&i<4;i++)e[i]=ext[i]; e[i]=0; tfit(t,e,26,8); ftx(px+15-txw(t)/2,y+19,t,0x6b7686,0xf4f6fa); } }
static void fm_label(int x,int y,int w,const char*n,int sel,u32 bg){ char a[64],b[64]; int i=0,px=0;   // nome em ate 2 linhas, centrado
  while(n[i]){ int d=uadv((u8)n[i]); if(px+d>w)break; px+=d; i++; } if(!i&&n[0])i=1;
  if(!n[i]){ scpy(a,n,64); b[0]=0; } else { scpy(a,n,i+1); tfit(b,n+i,w,64); }
  for(int k=0;k<2;k++){ const char*s=k?b:a; if(!s[0])break; int tw=txw(s),tx=x+(w-tw)/2,ty=y+k*16; if(sel)fill(tx-3,ty,tw+6,16,acc); else lf=bg; text(tx,ty,s,0xffffff,-1,1); } }
static void dfiles(Win*w,int cx,int cy,int cw,int ch){ Fm*f=&fm[w->ti]; fm_geo(f,cw,ch);
  int ah=ch-FM_TOP-FM_SB,ax=cx+FM_SW,aw=cw-FM_SW,ay=cy+FM_TOP; u32 dim=light?0x5a6472:0xa9b4c2,ic=light?0x505a68:0xc8d0da;
  fill(cx,cy,cw,ch,FM_BG);
  fill(cx,cy,cw,FM_TOP,FM_BAR); fill(cx,cy+FM_TOP-1,cw,1,FM_LN);   // menus + ferramentas
  { int px=cx+6; for(int i=0;i<4;i++){ ftx(px+8,cy+3,fm_mt[i],0xffffff,FM_BAR); px+=txw(fm_mt[i])+16; } }
  { static const u8 tb[]={IC_BACK,IC_NEXT,IC_UP,IC_HOME}; for(int i=0;i<4;i++){ int bx=cx+6+i*30,by=cy+FM_MB+4; box(bx,by,28,28,FM_LN); icon(bx+6,by+6,tb[i]); }
    for(int v=0;v<2;v++){ int bx=cx+cw-64+v*30,by=cy+FM_MB+4; if(v==f->view)fill(bx,by,28,28,FM_HOV); box(bx,by,28,28,FM_LN);
      if(!v){ for(int q=0;q<4;q++)fill(bx+7+(q&1)*8,by+7+(q>>1)*8,6,6,ic); } else for(int q=0;q<3;q++){ fill(bx+7,by+8+q*6,3,2,ic); fill(bx+12,by+8+q*6,10,2,ic); } }
    int px0=cx+126,pw=cw-196,py=cy+FM_MB+5;   // caminho em migalhas
    if(pw>40){ fill(px0,py,pw,26,FM_BG); box(px0,py,pw,26,FM_LN); fm_crumbs(f,128,pw-4);
      for(int i=cr_a;i<cr_n;i++){ char t[44],u[44]; fm_crumb_lab(f,i,t); int cur=i==cr_n-1,bx=cx+cr_x[i]; u32 b=cur?FM_HOV:FM_BG; fill(bx,py+2,cr_w[i],22,b); if(i>cr_a)fill(bx,py+5,1,16,FM_LN);
        int room=px0+pw-2-bx-14; tfit(u,t,room<8?8:room,44); ftx(bx+7,py+5,u,0xffffff,b); } } }
  fill(cx,ay,FM_SW,ah,FM_SID); fill(cx+FM_SW-1,ay,1,ah,FM_LN);   // sidebar
  for(int i=0;i<FM_NPL;i++){ int y=ay+6+i*22; if(y+22>ay+ah)break; char p[96];
    if(!fm_place(i,p)){ ftx(cx+12,y+3,fm_pn[i],dim,FM_SID); continue; }
    int cur=seq(p,f->path); u32 b=cur?FM_HOV:FM_SID; if(cur)fill(cx+4,y,FM_SW-9,22,b); icon(cx+12,y+3,fm_pi[i]); char t[32]; tfit(t,fm_pn[i],FM_SW-44,32); ftx(cx+34,y+3,t,0xffffff,b); }
  fill(ax,ay,aw,ah,FM_BG);   // itens
  if(!f->ne)ftx(ax+(aw-txw("Pasta vazia"))/2,ay+ah/2-8,"Pasta vazia",dim,FM_BG);
  if(!f->view){ for(int r=0;r<f->vr;r++)for(int c=0;c<f->cols;c++){ int k=f->top+r*f->cols+c; if(k>=f->ne)break; int x=ax+4+c*FM_CW,y=ay+4+r*FM_CH,sel=k==f->sel; u32 b=sel?FM_HOV:FM_BG;
      if(sel)rbox(x+2,y+2,FM_CW-4,FM_CH-4,b); if(f->d[k])fm_bigdir(x+(FM_CW-48)/2,y+8); else fm_bigfile(x+(FM_CW-48)/2,y+8,b,fm_ext(f->n[k])); fm_label(x+4,y+54,FM_CW-8,f->n[k],sel,b); } }
  else { int sx=ax+aw-96-86,tx=ax+aw-96; fill(ax,ay,aw,22,FM_BAR); fill(ax,ay+21,aw,1,FM_LN);
    static const char*hn[]={"Nome","Tamanho","Tipo"}; int hx[3]={ax+30,sx,tx};
    for(int i=0;i<3;i++){ ftx(hx[i],ay+3,hn[i],i==f->sortk?0xffffff:dim,FM_BAR); if(i==f->sortk){ int ax2=hx[i]+txw(hn[i])+6; for(int q=0;q<4;q++)fill(ax2+q,ay+9+q,7-2*q,1,dim); } }
    for(int r=0;r<f->vr&&f->top+r<f->ne;r++){ int k=f->top+r,y=ay+26+r*22,sel=k==f->sel; u32 b=sel?acc:FM_BG; if(sel)fill(ax+2,y,aw-8,22,acc);
      icon(ax+8,y+3,f->d[k]?IC_FILES:IC_FILE); char nt[64],kd[12]; tfit(nt,f->n[k],sx-ax-34,64); ftx(ax+30,y+3,nt,0xffffff,b);
      if(!f->d[k]){ char zb[12]; fm_fmt(f->sz[k],zb); ftx(tx-12-txw(zb),y+3,zb,sel?0xffffff:dim,b); } fm_kind(f->d[k],f->n[k],kd); ftx(tx,y+3,kd,sel?0xffffff:dim,b); } }
  { int tr=(f->ne+f->cols-1)/f->cols; if(tr>f->vr){ int y0=ay+(f->view?26:2),sh=ah-(f->view?26:2)-2,bh=sh*f->vr/tr; if(bh<14)bh=14; int by=y0+(sh-bh)*(f->top/f->cols)/(tr-f->vr); fill(ax+aw-6,y0,4,sh,FM_BAR); fill(ax+aw-6,by,4,bh,0x6b7686); } }   // rolagem
  fill(cx,cy+ch-FM_SB,cw,FM_SB,FM_BAR); fill(cx,cy+ch-FM_SB,cw,1,FM_LN);   // status
  { char s[44],t[12]; if(f->st[0])scpy(s,f->st,44); else if(f->sel>=0){ scpy(s,f->n[f->sel],30); if(!f->d[f->sel]){ char zb[12]; fm_fmt(f->sz[f->sel],zb); scat(s,"  ",44); scat(s,zb,44); } }
    else { scpy(s,utoa(f->ne,t),44); scat(s,f->ne==1?" item":" itens",44); if(f->hid)scat(s," (com ocultos)",44); } ftx(cx+8,cy+ch-FM_SB+3,s,dim,FM_BAR); } }
