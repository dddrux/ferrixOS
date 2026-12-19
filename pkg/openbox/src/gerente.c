static int add_win(int type); static int app_init(Win*w,int type);
static void close_win(int i);
static void raise_win(int i){ int p=-1;for(int k=0;k<nz;k++)if(zo[k]==i)p=k; if(p<0)return; for(int k=p;k<nz-1;k++)zo[k]=zo[k+1]; zo[nz-1]=i; }
static void wdamage(int i){Win*w=&ws[i];damage(w->x,w->y,w->w,w->h);}
static void set_focus(int i){ if(focus==i)return; if(focus>=0&&ws[focus].used)wdamage(focus); focus=i; if(i>=0){raise_win(i);wdamage(i);} }
static void focus_top(void){ for(int k=nz-1;k>=0;k--)if(!ws[zo[k]].min){set_focus(zo[k]);return;} focus=-1; }
// emulador em janela: o gba grava cada quadro em /tmp/gba.fb e le as teclas de /tmp/gba.keys
static const char*grom=0; static char gpath[96]; /* ROM atual: 0 = janela GBA vazia (tela preta) */ static u32 gbuf[240*160],gnovo[240*160]; static long gpid; static int gfd=-1,gkfd=-1; static unsigned short gkeys; static unsigned gseq; static volatile u32*gshm; static int gsk=-1; // q04: quadro do gba em memoria compartilhada (chave GKEY): [0]=contador, 16 bytes de cabecalho, 2 quadros; gsk acorda o rx por quadro
#define GKEY 0x6742
#define GSZ (16+2*240*160*4)
static void gba_send(void){ if(gkfd>=0){ S3(19,gkfd,0,0); S3(4,gkfd,&gkeys,2); } }
static int gba_start(void){ static char*av[]={"gba","-w",0,0},*ev[]={0}; av[2]=(char*)grom;
  if(gpid>0)return -1;
  int rom=grom[0]=='/',sv[2]={-1,-1}; gkfd=S3(5,"/tmp/gba.keys",0x242,0644); if(gkfd<0)return -1;
  if(rom){ if(!gshm){ long m=sc(192,0,GSZ,3,0x21,GKEY,0); if(m<0&&m>-4096)return -1; gshm=(volatile u32*)m; }
    long a[4]={1,1|0x800,0,(long)sv}; if(S2(102,8,a)<0)return -1; gsk=sv[0]; gseq=gshm[0]; }
  else{ gfd=S3(5,"/tmp/gba.fb",0x242,0644); if(gfd<0)return -1; gseq=0; }
  gkeys=0; gba_send(); memset(gbuf,0,sizeof gbuf);
  gpid=S0(2); if(gpid==0){ if(rom)S2(63,sv[1],15); if(grom[0]!='/'){ av[0]="f3ddemo"; S3(11,"/home/live/f3ddemo",av,ev); S1(1,127); } long r=S2(5,av[2],0); if(r<0)av[2]="/home/live/demo.gba"; else S1(6,r);
    char*ag[]={"gba","-w","-f",av[2],0}; S3(11,"/home/live/gba",ag,ev); S3(11,"/bin/gba",ag,ev); S1(1,127); }
  if(sv[1]>=0)S1(6,sv[1]); if(gpid<=0&&gsk>=0){ S1(6,gsk); gsk=-1; }
  return gpid>0?0:-1; }
static char err_nm[24]; static int err_sg;
static void errsig(char*b,int s){ const char*n=s==11?"SIGSEGV acesso invalido":s==4?"SIGILL instrucao invalida":s==8?"SIGFPE erro aritmetico":s==7?"SIGBUS barramento":s==6?"SIGABRT abortado":"Sinal"; int i=0; while(n[i]&&i<30){b[i]=n[i];i++;} b[i++]=' ';b[i++]='('; if(s>=10)b[i++]='0'+(s/10)%10; b[i++]='0'+s%10; b[i++]=')'; b[i]=0; }
static void err_show(const char*nm,int sg){ scpy(err_nm,nm,24); err_sg=sg; if(add_win(T_ERR)>=0)damage(0,0,W,H); }
static void gba_fin(void){ if(gfd>=0)S1(6,gfd); if(gkfd>=0)S1(6,gkfd); if(gsk>=0)S1(6,gsk); gfd=gkfd=gsk=-1; }
static void gba_stop(void){ gkeys=0x8000; gba_send(); }
static int add_win(int type){
  if(type==T_APPEAR||type==T_TASKS||type==T_GBA||type==T_ERR)for(int k=0;k<MAXW;k++)if(ws[k].used&&ws[k].type==type){ ws[k].min=0; set_focus(k); wdamage(k); return k; }
  int i=-1;for(int k=0;k<MAXW;k++)if(!ws[k].used){i=k;break;} if(i<0)return -1; Win*w=&ws[i]; memset(w,0,sizeof*w);
  int n=nz; w->used=1;w->type=type;w->x=40+(n%8)*28;w->y=30+(n%8)*24;
  if(type==T_TERM){ int ti=-1; for(int t=0;t<MAXT;t++){int u=0;for(int k=0;k<MAXW;k++)if(ws[k].used&&ws[k].type==T_TERM&&ws[k].ti==t)u=1; if(!u){ti=t;break;}}
    if(ti<0){w->used=0;return -1;} w->ti=ti;w->w=8*80+4+4;w->h=TH+16*24+8;scpy(w->title,"rxterm",24);
    Term*t=&tm[ti];memset(t,0,sizeof*t);t->n=1;S1(12,home_());S2(183,t->cwd,sizeof t->cwd);if(!t->cwd[0])scpy(t->cwd,"/",96);
    ts(t,"Ferrix rx terminal. Digite 'help'.\n");tprompt(t); }
  else if(type==T_GBA){ if(grom&&grom[0]&&gba_start()<0){w->used=0;return -1;} w->w=480+4;w->h=TH+320+2;scpy(w->title,(!grom||!grom[0]||grom[0]=='/')?"GBA":"Demo 3D",24); }
  else if(type==T_CLOCK){w->w=300;w->h=TH+110;scpy(w->title,"rxclock",24);}
  else if(type==T_ERR){w->w=340;w->h=TH+130;scpy(w->title,"Erro",24);}
  else if(type>=T_NOTES){ if(app_init(w,type)<0){w->used=0;return -1;} }
  else {w->w=360;w->h=TH+150;scpy(w->title,"Sobre o rx",24);}
  modo_encaixa(&w->x,&w->y,&w->w,&w->h,W,H-PH); // tela pequena (640x480): janela nasce inteira dentro dela
  zo[nz++]=i; set_focus(i); wdamage(i); return i; }
static void close_win(int i){ if(ws[i].type==T_GBA)gba_stop(); wdamage(i);ws[i].used=0; int p=0;for(int k=0;k<nz;k++)if(zo[k]!=i)zo[p++]=zo[k]; nz=p; if(focus==i){focus=-1;focus_top();} }
// GBA como aplicativo unico (estilo mGBA): r==0 abre a janela vazia (tela preta); r="/caminho.gba" carrega/troca a ROM; "cubo"/"corredor" = demos 3D.
static void gba_wait(void){ int st; for(int n=0;n<50;n++){ long wr=S3(114,gpid,&st,1); if(wr==gpid||wr==-10)break; long ts[2]={0,40000000}; S2(162,ts,0); if(n==25)S2(37,gpid,9); } } // max ~2 s, kill -9 apos 1 s
static void gba_load(const char*r){ int k=-1; for(int i=0;i<MAXW;i++)if(ws[i].used&&ws[i].type==T_GBA){k=i;break;}
  if(gpid>0&&r&&grom&&seq(r,grom)&&k>=0){ ws[k].min=0; set_focus(k); wdamage(k); return; } // ja roda essa ROM
  if(gpid>0){ gba_stop(); gba_wait(); gpid=0; gba_fin(); }
  if(r&&r[0]=='/'){ scpy(gpath,r,96); r=gpath; } grom=r;
  if(k<0){ add_win(T_GBA); damage(0,H-PH,W,PH); return; } // add_win inicia a ROM, se houver
  Win*w=&ws[k]; w->min=0; if(r&&r[0]&&gba_start()<0)grom=0; scpy(w->title,(!grom||!grom[0]||grom[0]=='/')?"GBA":"Demo 3D",24); set_focus(k); wdamage(k); damage(0,H-PH,W,PH); }


// app exclusivo (jogo em tela cheia, ex.: Rustcraft): o rx fecha o teclado/mouse e para de desenhar enquanto o filho roda, e redesenha tudo quando ele sai
static long xpid; static const char*xreq;
