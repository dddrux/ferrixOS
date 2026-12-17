// P16: "Abrir com" no gerenciador de arquivos. Logica pura em assoc.h; aqui so E/S e janelas.
#include "assoc.h"
static const char AC_SYS[]="/etc/abrir-com",AC_DIR[]="/home/live/.config",AC_USR[]="/home/live/.config/abrir-com";
static char ac_path[96],ac_e[8],ac_g[96],ac_tx[10][28],ac_cb[4096]; static int ac_c[8],ac_n;
static int ac_rd(const char*p,char*b,int max){ long fd=S2(5,p,0); if(fd<0)return 0; long n=S3(3,fd,b,max-1); S1(6,fd); if(n<0)n=0; b[n]=0; return (int)n; }
static void ac_load(void){ char b[1024]; ac_parse(&ac_sys,b,ac_rd(AC_SYS,b,sizeof b)); ac_parse(&ac_usr,b,ac_rd(AC_USR,b,sizeof b)); }
static int ac_save(void){ char b[1024]; int l=ac_ser(b,sizeof b); S2(39,AC_DIR,0755); long fd=S3(5,AC_USR,0x242,0644); if(fd<0)return -1; S3(4,fd,b,l); S1(6,fd); return (int)S0(36); }
static void gba_open(const char*r){ if(gpid>0&&!seq(r,ac_g)){ int st; for(int i=0;i<MAXW;i++)if(ws[i].used&&ws[i].type==T_GBA)close_win(i); gba_stop(); S3(114,gpid,&st,0); gpid=0; S1(6,gfd); S1(6,gkfd); gfd=gkfd=-1; }
  scpy(ac_g,r,96); grom=ac_g; add_win(T_GBA); damage(0,H-PH,W,PH); }
// copia a imagem .ppm para o papel de parede (hdwp le /home/live/wallpaper.ppm); devolve mensagem (<=39 chars)
static const char*ac_wall(const char*p){ long a=S2(5,p,0); if(a<0)return "nao foi possivel abrir"; long sz=S3(19,a,0,2); S3(19,a,0,0); if(sz<64||sz>(8<<20)){S1(6,a);return "imagem invalida (max 8 MB)";}
  S2(39,"/home/live",0755); long b=S3(5,"/home/live/wallpaper.ppm",0x242,0644); if(b<0){S1(6,a);return "nao foi possivel gravar";} long n,t=0; while((n=S3(3,a,ac_cb,sizeof ac_cb))>0){ if(S3(4,b,ac_cb,n)!=n){t=-1;break;} } S1(6,a); S1(6,b);
  if(n<0||t<0)return "falhou ao copiar"; setwp(wp>0?wp:1); S0(36); return "papel de parede definido (so .ppm P6)"; }
static void ac_go(Fm*f,const char*p,int app){ const char*b=p; for(const char*q=p;*q;q++)if(*q=='/')b=q+1; if(app<0){ char e[8]; ac_ext(b,e); ac_load(); app=ac_res(e); }
  f->st[0]=0; if(app==AP_GBA)gba_open(p); else if(app==AP_WALL)scpy(f->st,ac_wall(p),40); else { scpy(ac_g,p,96); pend=ac_g; add_win(T_NOTES); pend=0; } }
// monta o submenu "Abrir com" para o item selecionado (chamado antes de abrir o menu de contexto)
static void ac_prep(Fm*f){ int k=0; ac_n=0; if(f->sel<0||f->d[f->sel]){ m_ow[0]=(MI){"(selecione um arquivo)",IC_FILE,0,0}; m_ow[1]=(MI){0,0,0,0}; return; }
  fm_full(f,f->sel,ac_path); char e[8]; ac_ext(f->n[f->sel],e); scpy(ac_e,e,8); ac_load(); ac_n=ac_cand(e,ac_c);
  for(int i=0;i<ac_n;i++){ scpy(ac_tx[i],ap_nm[ac_c[i]],28); m_ow[k++]=(MI){ac_tx[i],IC_FILES,160+i,0}; }
  if(e[0]){ m_ow[k++]=(MI){"-",0,0,0}; for(int i=0;i<ac_n;i++){ char*d=ac_tx[4+i]; scpy(d,"Sempre: ",28); scat(d,ap_nm[ac_c[i]],28); m_ow[k++]=(MI){d,IC_UP,170+i,0}; } } m_ow[k]=(MI){0,0,0,0}; }
static void ac_act(int a){ Win*w=&ws[mwin]; if(!w->used||w->type!=T_FILES)return; Fm*f=&fm[w->ti]; int i=a%10; if(i>=ac_n)return; int ap=ac_c[i];
  if(a>=170&&ac_e[0]){ ac_load(); ac_put(&ac_usr,ac_e,ap); int sv=ac_save(); ac_go(f,ac_path,ap); if(ap!=AP_WALL){ scpy(f->st,sv<0?"associacao NAO salva":"associacao salva",40); } } else ac_go(f,ac_path,ap); wdamage(mwin); }
