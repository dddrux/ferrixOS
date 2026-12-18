// ---- Ajustes (layout GNOME: barra lateral + grupos). Paginas (w->ti): 0 Aparencia, 1 Teclado, 2 Tela, 3 Rede, 4 Sistema, 5 Atualizacoes, 6 Sobre. ----
static int ttop,tsel=-1,tselpid=-1; static void setwp(int n); static void apply_res(int nw,int nh); static void modes_load(void); static int nmodes,mdw[8],mdh[8];
#define NWP 1
#define NPG 13
static void logo_draw(int x,int y){ int w=flogo[0]|flogo[1]<<8,h=flogo[2]|flogo[3]<<8; const u8*a=flogo+4;   /* nome "Ferrix" do logo, alfa 8 bits, azul #1D6FEB */
  for(int r=0;r<h;r++){ int yy=y+r; if(yy<cy0||yy>=cy1)continue; u32*p=scn+yy*W; for(int c=0;c<w;c++){ int xx=x+c; if(xx<cx0||xx>=cx1)continue; u32 al=a[r*w+c]; if(al)p[xx]=al>250?0x1d6feb:ab(p[xx],0x1d6feb,al); } } }
static const char*const cfg_pg[NPG]={"Aparencia","Teclado","Tela","Rede","Sistema","Atualizacoes","Sobre","Som","Energia","Mouse","Data e hora","Apps padrao","Personalizar"};
static const unsigned char ord[NPG]={0,12,2,7,8,1,9,3,10,11,5,4,6}; // ordem na barra lateral (w->ti guarda o id da pagina)
static int opg_y0(int pg,int cy); static int opg_draw(int pg,int cx,int cy,int cw); static int opg_click(int pg,int cx,int cy,int cw); static void cfg_save(void); static void cfg_boot(void); static int mode_set(int nw,int nh);
static char i_temp[20],i_fan[40],i_acpi[44]; // /proc/power
static char upd[1024]; // /var/lib/pkgidx/updates: linhas "nome atual novo" (gravado por `sudo pkg update`)
static int alen(const char*s){ int n=0; while(s[n])n++; return n; }
static void abtn(int x,int y,int w,int h,const char*t,int on){ rbox(x,y,w,h,0x434c5a); rbox(x+1,y+1,w-2,h-2,on?acc:0x2d343f); text(x+(w-txw(t))/2,y+(h-16)/2,t,0xffffff,-1,1); }
static const char*sfind(const char*h,const char*n){ for(;*h;h++){ int i=0; while(n[i]&&h[i]==n[i])i++; if(!n[i])return h; } return 0; }
static int fld(const char*b,const char*k,char*o,int max){ const char*p=sfind(b,k); if(!p)return 0; while(*p&&*p!=':')p++; if(!*p)return 0; p++; while(*p==' '||*p=='\t')p++;
  int i=0; while(*p&&*p!='\n'&&i<max-1)o[i++]=*p++; while(i>0&&o[i-1]==' ')i--; o[i]=0; return i>0; }
static int rdfile(const char*p,char*b,int n){ long fd=S2(5,p,0); if(fd<0){b[0]=0;return 0;} long r=S3(3,fd,b,n-1); S1(6,fd); if(r<0)r=0; b[r]=0; return (int)r; }
static char i_host[24],i_cpu[44],i_mem[20],i_kern[32],i_res[20],i_up[24],i_free[20],i_proc[8],i_ip[20],i_mask[20],i_gw[20],i_dns[20],i_mac[20],i_dhcp[16],i_wst[12],i_ssid[34]; static u32 hf_kb,ht_kb;
static u32 kbf(const char*b,const char*k){ char t[24]; u32 v=0; if(fld(b,k,t,24))for(int i=0;t[i]>='0'&&t[i]<='9';i++)v=v*10+(t[i]-'0'); return v; }
static void tok(const char*b,const char*k,char*o,int max,int sp){ const char*p=sfind(b,k); int i=0; if(p){ p+=alen(k); while(*p&&*p!='\n'&&(!sp||*p!=' ')&&i<max-1)o[i++]=*p++; } o[i]=0; if(!i)scpy(o,"-",max); }
static void cfg_load(void){ static char cb[2048],un[400]; char t[24]; int k;
  rdfile("/var/lib/pkgidx/updates",upd,sizeof upd);
  { int pw=0; for(k=0;k<MAXW;k++)if(ws[k].used&&ws[k].type==T_APPEAR&&(ws[k].ti==4||ws[k].ti==8))pw=1; // /proc/power le MSR/EC: so nas paginas Sistema/Energia (antes lia a cada clique e podia travar)
    if(pw){ { long fd=S3(5,"/proc/power",1,0); if(fd>=0){ S3(4,fd,"r",1); S1(6,fd); } } /* pede ao kernel atualizar sensores (max. 1x/3 s); a leitura abaixo so devolve o cache */ rdfile("/proc/power",cb,sizeof cb); if(!fld(cb,"cpu_temp",i_temp,20))scpy(i_temp,"-",20); if(!fld(cb,"fan",i_fan,40))scpy(i_fan,"-",40); if(!fld(cb,"acpi",i_acpi,44))scpy(i_acpi,"-",44); }
    else if(!i_temp[0]){ scpy(i_temp,"-",20); scpy(i_fan,"-",40); scpy(i_acpi,"-",44); } }
  rdfile("/proc/cpuinfo",cb,sizeof cb); if(!fld(cb,"model name",i_cpu,44))scpy(i_cpu,"Desconhecido",44);
  rdfile("/proc/meminfo",cb,sizeof cb); u32 kb=0; if(fld(cb,"MemTotal",t,24)){ for(k=0;t[k]>='0'&&t[k]<='9';k++)kb=kb*10+(t[k]-'0'); }
  { u32 mib=kb/1024; char n[12]; if(mib>=1024){ u32 g=mib*10/1024; scpy(i_mem,utoa(g/10,n),20); scat(i_mem,".",20); scat(i_mem,utoa(g%10,n),20); scat(i_mem," GiB",20); }
    else { scpy(i_mem,utoa(mib,n),20); scat(i_mem," MiB",20); } }
  { char n[12]; u32 fk=hf_kb=kbf(cb,"HeapFree"); ht_kb=kbf(cb,"HeapTotal"); u32 fm=fk/1024; scpy(i_free,utoa(fm,n),20); scat(i_free," MiB",20);
    rdfile("/proc/uptime",cb,sizeof cb); u32 sec=0; for(k=0;cb[k]>='0'&&cb[k]<='9';k++)sec=sec*10+(cb[k]-'0'); i_up[0]=0;
    if(sec>=3600){ scpy(i_up,utoa(sec/3600,n),24); scat(i_up," h ",24); } scat(i_up,utoa(sec%3600/60,n),24); scat(i_up," min ",24); scat(i_up,utoa(sec%60,n),24); scat(i_up," s",24); }
  memset(un,0,sizeof un); S1(122,un); scpy(i_host,un+65,24); if(!i_host[0])scpy(i_host,"ferrix",24);
  scpy(i_kern,"Ferrix",32); rdfile("/proc/version",cb,sizeof cb); { const char*v=sfind(cb,"version "); if(v){ v+=8; scat(i_kern," ",32); int n=alen(i_kern); while(*v&&*v!=' '&&*v!='\n'&&n<31)i_kern[n++]=*v++; i_kern[n]=0; } }
  { char n[12]; scpy(i_res,utoa(W,n),20); scat(i_res," x ",20); scat(i_res,utoa(H,n),20); }
  rdfile("/proc/tasks",cb,sizeof cb); { int c=0; char n[12]; for(k=0;cb[k];k++)if(cb[k]=='\n')c++; scpy(i_proc,utoa(c>0?c-1:0,n),8); }
  rdfile("/proc/net",cb,sizeof cb); if(sfind(cb,"mac ")){ tok(cb,"mac ",i_mac,20,1); tok(cb,"ip ",i_ip,20,1); tok(cb,"mascara ",i_mask,20,1); tok(cb,"gw ",i_gw,20,1); tok(cb,"dns ",i_dns,20,1); tok(cb,"dhcp ",i_dhcp,16,1); } else { scpy(i_mac,"-",20); scpy(i_ip,"Sem rede",20); scpy(i_mask,"-",20); scpy(i_gw,"-",20); scpy(i_dns,"-",20); scpy(i_dhcp,"-",16); }
  rdfile("/proc/wifi",cb,sizeof cb); if(sfind(cb,"state ")){ tok(cb,"state ",i_wst,12,1); tok(cb,"ssid ",i_ssid,34,0); } else { scpy(i_wst,"nodev",12); scpy(i_ssid,"-",34); } }
#define PX (cx+166)
#define PW (cw-182)
#define Y_THEME (cy+48)
#define Y_ACC (Y_THEME+40+28)
#define Y_WP (Y_THEME+162+14+22)
#define RH 34
static void grp(int x,int y,int w,int n){ rbox(x,y,w,n*RH,0x363b44); for(int i=1;i<n;i++)fill(x+8,y+i*RH,w-16,1,0x2b2f36); }
static void crow(int x,int y,int w,int i,const char*k,const char*v){ y+=i*RH; text(x+12,y+9,k,0xe6e6e6,-1,1); text(x+w-12-txw(v),y+9,v,0x9aa3ad,-1,1); }
static void dappear(Win*w,int cx,int cy,int cw,int ch){ int pg=w->ti; if(pg<0||pg>=NPG)pg=0;
  fill(cx,cy,150,ch,0x23272e); fill(cx+150,cy,cw-150,ch,0x2b2f36); fill(cx+150,cy+32,cw-150,1,0x3a4049);
  for(int i=0;i<NPG;i++){ int y=cy+8+i*RH; if(ord[i]==pg)rbox(cx+6,y,138,30,acc); else lf=0x23272e; text(cx+18,y+7,cfg_pg[ord[i]],0xffffff,-1,1); }
  lf=0x2b2f36; text(cx+150+(cw-150-txw(cfg_pg[pg]))/2,cy+8,cfg_pg[pg],0xffffff,-1,1);
  int bx=PX+PW-12-150;
  if(pg==0){ grp(PX,Y_THEME,PW,1); fill(PX,Y_THEME,PW,40,0x363b44); fill(PX,Y_THEME+40,PW,122,0x363b44); fill(PX+8,Y_THEME+40,PW-16,1,0x2b2f36);
    text(PX+12,Y_THEME+12,"Tema",0xe6e6e6,-1,1); abtn(bx,Y_THEME+8,70,24,"Claro",light); abtn(bx+80,Y_THEME+8,70,24,"Escuro",!light);
    text(PX+12,Y_THEME+40+8,"Cor de destaque",0xe6e6e6,-1,1);
    for(int i=0;i<NACC;i++){ int x=PX+12+(i%6)*65,y=Y_ACC+(i/6)*28; if(acc==accs[i]){ rfill(x-2,y-1,60,24,0xffffff); rfill(x-1,y-2,58,26,0xffffff); } rfill(x+1,y,54,22,accs[i]); rfill(x,y+1,56,20,accs[i]); }
    text(PX,Y_WP-20,"Fundo de tela",0xb0b8c2,-1,1); fill(PX,Y_WP,PW,52,0x363b44); text(PX+12,Y_WP+10,"Lago",0xe6e6e6,-1,1); text(PX+12,Y_WP+30,"Outra imagem: /home/live/wallpaper.ppm",0xb0b8c2,-1,1); }
  else if(pg==1){ grp(PX,Y_THEME,PW,1); text(PX+12,Y_THEME+12,"Layout do teclado",0xe6e6e6,-1,1); abtn(bx,Y_THEME+8,70,24,"ABNT2",abnt2); abtn(bx+80,Y_THEME+8,70,24,"US",!abnt2); opg_draw(1,cx,cy,cw); }
  else if(pg==2){ int y1=Y_THEME-8; grp(PX,y1,PW,1); crow(PX,y1,PW,0,"Resolucao atual",i_res);
    text(PX,y1+RH+14,"Resolucoes disponiveis",0xb0b8c2,-1,1); int y2=y1+RH+36; fill(PX,y2,PW,(nmodes?nmodes:1)*RH,0x363b44);
    if(!nmodes)text(PX+12,y2+9,"Nenhuma outra resolucao disponivel",0x9aa3ad,-1,1);
    for(int i=0;i<nmodes;i++){ char t[24],n[12]; scpy(t,utoa(mdw[i],n),24); scat(t," x ",24); scat(t,utoa(mdh[i],n),24); int cu=(mdw[i]==W&&mdh[i]==H);
      if(i)fill(PX+8,y2+i*RH,PW-16,1,0x2b2f36); text(PX+12,y2+i*RH+9,t,0xe6e6e6,-1,1); abtn(PX+PW-12-90,y2+i*RH+5,90,24,cu?"Atual":"Aplicar",cu); } }
  else if(pg==3){ grp(PX,Y_THEME-8,PW,2); crow(PX,Y_THEME-8,PW,0,"Wi-Fi",i_wst); crow(PX,Y_THEME-8,PW,1,"Rede sem fio",i_ssid);
    int y2=Y_THEME-8+2*RH+14; grp(PX,y2,PW,6); crow(PX,y2,PW,0,"Endereco IP",i_ip); crow(PX,y2,PW,1,"Mascara",i_mask); crow(PX,y2,PW,2,"Gateway",i_gw); crow(PX,y2,PW,3,"DNS",i_dns); crow(PX,y2,PW,4,"MAC (eth0)",i_mac); crow(PX,y2,PW,5,"DHCP",i_dhcp); }
  else if(pg==4){ int y1=Y_THEME-8; grp(PX,y1,PW,5); crow(PX,y1,PW,0,"Memoria total",i_mem); crow(PX,y1,PW,1,"Memoria livre",i_free); crow(PX,y1,PW,2,"Processos",i_proc); crow(PX,y1,PW,3,"Tempo ligado",i_up); crow(PX,y1,PW,4,"Processador",i_cpu);
    int y2=y1+5*RH+14; fill(PX,y2,PW,56,0x363b44); text(PX+12,y2+8,"Uso da memoria do sistema",0xe6e6e6,-1,1); int bw=PW-24; fill(PX+12,y2+32,bw,12,0x23272e);
    u32 us=ht_kb>hf_kb?ht_kb-hf_kb:0; int fw=ht_kb>63?(int)((us>>6)*bw/(ht_kb>>6)):0; if(fw>bw)fw=bw; if(fw>0)fill(PX+12,y2+32,fw,12,acc);
    int y3=y2+56+14; grp(PX,y3,PW,3); crow(PX,y3,PW,0,"Temperatura da CPU",i_temp); crow(PX,y3,PW,1,"Ventoinha",i_fan); crow(PX,y3,PW,2,"Energia (ACPI)",i_acpi); }
  else if(pg==5){ int y1=Y_THEME-8,n=0; const char*p=upd; while(*p){ n++; while(*p&&*p!='\n')p++; if(*p)p++; } if(n>8)n=8;
    if(!n){ grp(PX,y1,PW,1); text(PX+12,y1+9,"Nenhuma atualizacao encontrada",0xe6e6e6,-1,1); n=1; }
    else { grp(PX,y1,PW,n); p=upd; for(int i=0;i<n;i++){ char nm[32],v[40]; int a=0,b=0; while(*p&&*p!=' '&&*p!='\n'){ if(a<31)nm[a++]=*p; p++; } nm[a]=0; if(*p==' ')p++;
        while(*p&&*p!=' '&&*p!='\n'){ if(b<16)v[b++]=*p; p++; } v[b]=0; scat(v," -> ",40); if(*p==' ')p++; while(*p&&*p!='\n'){ if(b<36&&alen(v)<39){ int l=alen(v); v[l]=*p; v[l+1]=0; } p++; } if(*p)p++; crow(PX,y1,PW,i,nm,v); } }
    text(PX,y1+n*RH+14,"Atualizar (console): sudo pkg update; sudo pkg upgrade",0xb0b8c2,-1,1); }
  else if(pg>=7){ opg_draw(pg,cx,cy,cw); }
  else { logo_draw(cx+150+(cw-150-(flogo[0]|flogo[1]<<8))/2,cy+34);
    int y1=cy+128; grp(PX,y1,PW,4); crow(PX,y1,PW,0,"Nome do dispositivo",i_host); crow(PX,y1,PW,1,"Memoria",i_mem); crow(PX,y1,PW,2,"Processador",i_cpu); crow(PX,y1,PW,3,"Tela",i_res);
    int y2=y1+4*RH+14; grp(PX,y2,PW,4); crow(PX,y2,PW,0,"Nome do SO","Ferrix"); crow(PX,y2,PW,1,"Tipo do SO","32 bits (i686)"); crow(PX,y2,PW,2,"Kernel",i_kern); crow(PX,y2,PW,3,"Sistema de janelas","rx"); } }
#define IN(x,y,ww,hh) (mx>=(x)&&mx<(x)+(ww)&&my>=(y)&&my<(y)+(hh))
static void appear_click(int wi,int cx,int cy,int cw,int ch){ Win*w=&ws[wi]; (void)ch;
  for(int i=0;i<NPG;i++)if(IN(cx+6,cy+8+i*RH,138,30)){ w->ti=ord[i]; cfg_load(); if(ord[i]==2)modes_load(); wdamage(wi); return; }
  int bx=PX+PW-12-150;
  if(w->ti==0){ if(IN(bx,Y_THEME+8,70,24)&&!light){light=1;damage(0,0,W,H);} else if(IN(bx+80,Y_THEME+8,70,24)&&light){light=0;damage(0,0,W,H);}
    for(int i=0;i<NACC;i++)if(IN(PX+12+(i%6)*65,Y_ACC+(i/6)*28,56,22)){acc=accs[i];damage(0,0,W,H);}
    cfg_save(); }
  else if(w->ti==1){ if(IN(bx,Y_THEME+8,70,24))abnt2=1; else if(IN(bx+80,Y_THEME+8,70,24))abnt2=0; else opg_click(1,cx,cy,cw); cfg_save(); wdamage(wi); }
  else if(w->ti>=7){ if(opg_click(w->ti,cx,cy,cw)){ cfg_save(); if(w->ti==12)damage(0,0,W,H); wdamage(wi); } }
  else if(w->ti==2){ int y2=Y_THEME-8+RH+36; for(int i=0;i<nmodes;i++)if(IN(PX+PW-12-90,y2+i*RH+5,90,24)){ apply_res(mdw[i],mdh[i]); return; } } }

// ---- P15: opcoes genericas (varias paginas), gravacao em /home/live/.config/ferrix.conf e reaplicacao no boot ----
typedef struct{ const char*k,*lab; unsigned char pg,n,v,def; const char*s[6]; short val[6]; }Opt;
static Opt opts[]={
 {"atraso","Atraso da repeticao",1,4,1,1,{"250 ms","400 ms","600 ms","1 s"},{250,400,600,1000}},
 {"taxa","Velocidade da repeticao",1,3,1,1,{"Lenta","Normal","Rapida"},{80,35,20}},
 {"volume","Volume",7,5,3,3,{"0%","25%","50%","75%","100%"},{0,25,50,75,100}},
 {"mudo","Sons do sistema",7,2,0,0,{"Ligados","Mudo"},{0,1}},
 {"tela","Apagar a tela apos",8,4,0,0,{"Nunca","5 min","10 min","15 min"},{0,5,10,15}},
 {"vent","Ventoinha",8,2,0,0,{"Automatica","Maxima"},{0,1}},
 {"mvel","Velocidade do ponteiro",9,3,1,1,{"Lenta","Normal","Rapida"},{2,4,6}},
 {"mbot","Botao principal",9,2,0,0,{"Esquerdo","Direito"},{0,1}},
 {"macel","Aceleracao do ponteiro",9,2,0,0,{"Ligada","Desligada"},{1,0}},
 {"fuso","Ajuste do relogio",10,6,0,0,{"Nenhum","-5 h","-4 h","-3 h","-2 h","+1 h"},{0,-5,-4,-3,-2,1}},
 {"app_txt","Arquivos de texto",11,2,0,0,{"Notas","Terminal"},{0,1}},
 {"app_gba","Jogos GBA",11,2,0,0,{"GBA","Nenhum"},{0,1}},
 {"app_fpk","Pacotes .fpk",11,2,0,0,{"Terminal (pkg)","Atualizacoes"},{0,1}},
 {"forma","Cantos dos botoes",12,4,3,3,{"Retos","Cortados","Redondos","Suaves"},{0,1,2,3}},
 {"barra_cor","Cor da barra de tarefas",12,4,0,0,{"Escura","Preta","Grafite","Tingida"},{0,1,2,3}},
 {"jan_real","Janela aberta na barra",12,2,0,0,{"Sem realce","Sublinhado"},{0,1}},
 {"seguir","Janela do QEMU",12,2,0,0,{"Seguir tamanho","Tamanho fixo"},{1,0}},
};
#define NOPT (int)(sizeof opts/sizeof opts[0])
static int cres_w,cres_h;
static int ovl(const char*k){ for(int i=0;i<NOPT;i++){ const char*a=opts[i].k,*b=k; while(*a&&*a==*b){a++;b++;} if(!*a&&!*b)return opts[i].val[opts[i].v]; } return 0; }
static void cfg_apply(void){ ui_cant=ovl("forma"); ui_barra=ovl("barra_cor"); ui_real=ovl("jan_real"); rz_on=ovl("seguir"); rep_delay=ovl("atraso"); rep_rate=ovl("taxa"); mvel=ovl("mvel"); mouse_left=ovl("mbot"); mouse_accel=ovl("macel"); idle_min=ovl("tela"); tz_h=ovl("fuso"); }
static int opg_y0(int pg,int cy){ int b=cy+40; return pg==1||pg==10?b+RH+14:pg==8?b+3*RH+14:b; }
static int opg_rows(int pg,int*first){ int n=0; *first=-1; for(int i=0;i<NOPT;i++)if(opts[i].pg==pg){ if(*first<0)*first=i; n++; } return n; }
static int opg_draw(int pg,int cx,int cy,int cw){ int f,n=opg_rows(pg,&f),b=cy+40,y=opg_y0(pg,cy);
  if(pg==8){ grp(PX,b,PW,3); crow(PX,b,PW,0,"Temperatura da CPU",i_temp); crow(PX,b,PW,1,"Estado da ventoinha",i_fan); crow(PX,b,PW,2,"Energia (ACPI)",i_acpi); }
  if(pg==10){ char t[12]; clockstr(t,1); grp(PX,b,PW,1); crow(PX,b,PW,0,"Hora atual",t); }
  if(n){ grp(PX,y,PW,n); for(int i=0;i<n;i++){ Opt*o=&opts[f+i]; text(PX+12,y+i*RH+9,o->lab,0xe6e6e6,-1,1); abtn(PX+PW-12-150,y+i*RH+5,150,24,o->s[o->v],0); } }
  if(pg==7)text(PX,y+n*RH+14,"O volume e salvo; nenhum programa toca som ainda.",0xb0b8c2,-1,1);
  if(pg==8)text(PX,y+n*RH+14,"Qualquer tecla ou o mouse acorda a tela. Ventoinha: so salva.",0xb0b8c2,-1,1);
  if(pg==12)text(PX,y+n*RH+14,"As mudancas valem na hora e ficam salvas.",0xb0b8c2,-1,1);
  if(pg==11)text(PX,y+n*RH+14,"Usados pelo \"Abrir com\" (P16).",0xb0b8c2,-1,1);
  return n; }
static int opg_click(int pg,int cx,int cy,int cw){ int f,n=opg_rows(pg,&f),y=opg_y0(pg,cy);
  for(int i=0;i<n;i++)if(IN(PX+PW-12-150,y+i*RH+5,150,24)){ Opt*o=&opts[f+i]; o->v=(o->v+1)%o->n; cfg_apply(); return 1; } return 0; }
static const char CFG_DIR[]="/home/live/.config",CFG_FILE[]="/home/live/.config/ferrix.conf";
static char cfs[640],cfl[640];
static void cfg_save(void){ char n[12]; cfs[0]=0; int k;
  scat(cfs,"tema=",640); scat(cfs,light?"claro":"escuro",640); scat(cfs,"\ndestaque=",640); for(k=0;k<NACC&&accs[k]!=acc;k++); scat(cfs,utoa(k<NACC?k:0,n),640);
  scat(cfs,"\nteclado=",640); scat(cfs,abnt2?"abnt2":"us",640); scat(cfs,"\nres=",640); scat(cfs,utoa(W,n),640); scat(cfs,"x",640); scat(cfs,utoa(H,n),640); scat(cfs,"\n",640);
  for(int i=0;i<NOPT;i++){ scat(cfs,opts[i].k,640); scat(cfs,"=",640); scat(cfs,utoa(opts[i].v,n),640); scat(cfs,"\n",640); }
  { int same=1,i=0; for(;cfs[i]||cfl[i];i++)if(cfs[i]!=cfl[i]){same=0;break;} if(same)return; }
  S2(39,CFG_DIR,0755); long fd=S3(5,CFG_FILE,0x242,0644); if(fd<0){ scpy(cfl,cfs,640); return; } S3(4,fd,cfs,alen(cfs)); S1(6,fd); scpy(cfl,cfs,640); }
static int cnum(const char*p){ int v=0; while(*p>='0'&&*p<='9')v=v*10+*p++-'0'; return v; }
static void cfg_boot(void){ if(!rdfile(CFG_FILE,cfl,sizeof cfl)){ cfl[0]=0; cfg_apply(); return; }
  const char*p=cfl; while(*p){ char k[16]; int i=0; while(*p&&*p!='='&&*p!='\n'&&i<15)k[i++]=*p++; k[i]=0; if(*p!='='){ while(*p&&*p!='\n')p++; if(*p)p++; continue; } p++;
    const char*v=p; while(*p&&*p!='\n')p++; int vi=cnum(v);
    if(k[0]=='t'&&k[1]=='e'&&k[2]=='m')light=v[0]=='c';
    else if(k[0]=='d'&&k[1]=='e'){ if(vi<NACC)acc=accs[vi]; }
    else if(k[0]=='t'&&k[1]=='e'&&k[2]=='c')abnt2=v[0]=='a';
    else if(k[0]=='r'&&k[1]=='e'){ cres_w=vi; const char*x=v; while(*x>='0'&&*x<='9')x++; if(*x=='x')cres_h=cnum(x+1); }
    else for(int j=0;j<NOPT;j++){ const char*a=opts[j].k,*b=k; while(*a&&*a==*b){a++;b++;} if(!*a&&!*b&&vi<opts[j].n)opts[j].v=vi; }
    if(*p)p++; }
  cfg_apply(); if(cres_w&&(cres_w!=W||cres_h!=H)){ modes_load(); for(int i=0;i<nmodes;i++)if(mdw[i]==cres_w&&mdh[i]==cres_h){ mode_set(cres_w,cres_h); break; } } } // so aplica modos que o kernel lista
