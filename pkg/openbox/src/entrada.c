// ---------- entrada ----------
static int pick(int x,int y){ for(int k=nz-1;k>=0;k--){int i=zo[k];Win*w=&ws[i];if(!w->min&&x>=w->x&&x<w->x+w->w&&y>=w->y&&y<w->y+w->h)return i;} return -1; }
static void toggle_max(int i){ Win*w=&ws[i]; wdamage(i); if(!w->max){w->sx=w->x;w->sy=w->y;w->sw=w->w;w->sh=w->h;w->x=0;w->y=0;w->w=W;w->h=H-PH;w->max=1;} else {w->x=w->sx;w->y=w->sy;w->w=w->sw;w->h=w->sh;w->max=0;} wdamage(i); }
static void mgeom(Mn*m){ int h=4,w=130; for(const MI*i=m->it;i->t;i++){h+=mih(i);int l=txw(i->t)+56;if(l>w)w=l;} m->w=w;m->h=h; }
static void mdmg(void){ for(int L=0;L<menu_open;L++)damage(mn[L].x,mn[L].y,mn[L].w+1,mn[L].h+1); damage(0,H-PH,70,PH); }
static void menu_close(void){ mdmg(); menu_open=0; }
static int mhit(Mn*m,int px,int py){ if(px<m->x||px>=m->x+m->w||py<m->y||py>=m->y+m->h)return -2; int y=m->y+2,k=0; for(const MI*i=m->it;i->t;i++,k++){int h=mih(i);if(py<y+h)return k;y+=h;} return -1; }
static void dopen(int k){ if(k==0)add_win(T_FILES); else if(k==1)add_win(T_TERM); else if(k==2)add_win(T_NOTES); else if(k==3){ int w=add_win(T_FILES); if(w>=0){ fm_gop(&fm[ws[w].ti],9); wdamage(w); } }
  else { int o=-1; for(int q=0;q<MAXW;q++)if(ws[q].used&&ws[q].type==T_INST)o=q; if(o<0)add_win(T_INST); else { ws[o].min=0; set_focus(o); } damage(0,0,W,H); } }   // duplo clique num icone da area de trabalho
static void open_menu_w(const MI*it,int x,int y){ int y_in=y; Mn*m=&mn[0]; m->it=it; m->sel=-1; mgeom(m); if(y<0)y=H-PH-m->h; if(x+m->w>W)x=W-m->w; if(y+m->h>H-PH)y=H-PH-m->h; if(y<0)y=0; m->x=x;m->y=y; menu_open=1; menu_start=(it==m_root&&y_in<0); mdmg(); }
static void open_menu(int x,int y){ open_menu_w(m_root,x,y); }
static void open_sub(int k){ Mn*p=&mn[0],*m=&mn[1]; int y=p->y; for(int i=0;i<k;i++)y+=mih(p->it+i); m->it=(const MI*)p->it[k].sub; m->sel=-1; mgeom(m);
  m->x=p->x+p->w-3; if(m->x+m->w>W)m->x=p->x-m->w+3; m->y=y; if(m->y+m->h>H-PH)m->y=H-PH-m->h; menu_open=2; mdmg(); }
static char*wsa(char*d,const char*s){ while(*s)*d++=*s++; *d=0; return d; }
static char wf_tx[12][44]; static MI m_wifi[12];
static void wf_cmd(const char*s){ long fd=S3(5,"/proc/wifi",1,0); if(fd<0)return; int n=0; while(s[n])n++; S3(4,fd,s,n); S1(6,fd); }
static void wifi_menu(void){ int k=0; wf_read();
  char*d=wf_tx[k]; if(seq(wf_st,"nodev"))wsa(d,"Wi-Fi: sem adaptador"); else if(seq(wf_st,"up")){d=wsa(d,"Conectado: ");scpy(d,wf_ssid,22);} else if(seq(wf_st,"scan"))wsa(d,"Buscando redes..."); else if(seq(wf_st,"conn"))wsa(d,"Conectando..."); else wsa(d,"Desconectado");
  m_wifi[k]=(MI){wf_tx[k],IC_SYS,0,0}; k++; m_wifi[k]=(MI){"-",0,0,0}; k++;
  if(!wf_n&&!seq(wf_st,"nodev")){ wsa(wf_tx[k],"(nenhuma rede)"); m_wifi[k]=(MI){wf_tx[k],IC_SYS,0,0}; k++; }
  for(int i=0;i<wf_n&&k<9;i++){ char*e=wf_tx[k]; if(seq(wf_ssid,wf_ap[i].s)&&seq(wf_st,"up"))e=wsa(e,"> "); scpy(e,wf_ap[i].s,22); while(*e)e++; *e++=' '; *e++='0'+wf_ap[i].b; e=wsa(e,"/4"); if(wf_ap[i].sec)wsa(e," *"); m_wifi[k]=(MI){wf_tx[k],IC_SYS,210+i,0}; k++; }
  if(!seq(wf_st,"nodev")){ m_wifi[k]=(MI){"-",0,0,0}; k++; m_wifi[k]=(MI){"Buscar redes",IC_SYS,200,0}; k++; if(seq(wf_st,"up")){ m_wifi[k]=(MI){"Desconectar",IC_BACK,201,0}; k++; } }
  m_wifi[k]=(MI){0,0,0,0}; open_menu_w(m_wifi,W-170,-1); }
static void senha_key(int code){ int r=sn_key(code,kchar(code)); if(!r)return; if(r==2){ char c[128]; sn_cmd(c); wf_cmd(c); } if(r>1)sn_close(); damage(0,0,W,H); }
static void wifi_act(int a){ if(a==200)wf_cmd("scan\n"); else if(a==201)wf_cmd("disconnect\n"); else if(a>=210&&a-210<wf_n&&wf_ap[a-210].sec){ sn_open(wf_ap[a-210].s); damage(0,0,W,H); }
  else if(a>=210&&a-210<wf_n){ char c[96],*e=wsa(c,"connect\t"); e=wsa(e,wf_ap[a-210].s); wsa(e,"\t\n"); wf_cmd(c); } wf_read(); }
/* Energia: sincroniza o HOME, mostra a tela de aviso e chama reboot(88). Se a placa nao desligar por software (ate o P10/ACPI), a mensagem fica na tela. */
static void power(int a){ pwr=a==A_OFF?1:2; damage(0,0,W,H); render();
  if(gpid>0){ gba_stop(); gba_wait(); gpid=0; gba_fin(); } /* o jogo para de verdade antes de desligar */
  if(paste_pid>0){ for(int n=0;n<100;n++){ int st; long wr=S3(114,paste_pid,&st,1); if(wr==paste_pid||wr==-10)break; long ts[2]={0,50000000}; S2(162,ts,0); } } /* espera copia no pendrive (ate ~5 s) */
  S0(36); long r=S3(88,0xfee1dead,672274793,a==A_OFF?0x4321FEDC:0x01234567); if(r<0){ pwr=0; damage(0,0,W,H); } /* se o kernel recusar, volta a tela */ }
static void menu_act(int a){ if(a==A_RC){ xreq="/home/live/apps/rustcraft/bin/rustcraft"; return; } if(a==A_GBA||a==A_F3D1||a==A_F3D2){ gba_load(a==A_GBA?0:a==A_F3D1?"cubo":"corredor"); return; } if((a>=150&&a<160)||(a>=180&&a<200)){fm_menu(a);damage(0,0,W,H);return;} if(a>=160&&a<180){ac_act(a);damage(0,0,W,H);return;} if(a>=200){wifi_act(a);damage(0,H-PH,W,PH);return;} if(a==A_TASKS)add_win(T_TASKS); else if(a==A_TERM)add_win(T_TERM); else if(a==A_CLOCK)add_win(T_CLOCK); else if(a==A_ABOUT||a==A_KBD){ int k=add_win(T_APPEAR); if(k>=0)ws[k].ti=a==A_ABOUT?6:1; if(k>=0){cfg_load();wdamage(k);} } else if(a==A_THEME){light=!light;damage(0,0,W,H);} else if(a>=A_WP0&&a<A_WP0+5)setwp(a-A_WP0); else if(a==A_QUIT)quit_req=1; else if(a==A_OFF||a==A_REBOOT)power(a); else if(a==A_SUSP){ pwr=3; damage(0,0,W,H); } else if(a==A_APPEAR){ int k=add_win(T_APPEAR); if(k>=0)ws[k].ti=0; } else if(a==A_FILES)add_win(T_FILES); else if(a==A_NOTES)add_win(T_NOTES); else if(a==A_CALC)add_win(T_CALC);
  else if(a==A_WMAX){toggle_max(mwin);} else if(a==A_WMIN){ws[mwin].min=1;wdamage(mwin);focus_top();} else if(a==A_WCLOSE)close_win(mwin); damage(0,H-PH,W,PH); }
static void menu_hover(void){ for(int L=menu_open-1;L>=0;L--){ Mn*m=&mn[L]; int k=mhit(m,mx,my); if(k==-2)continue; const MI*it=k>=0?m->it+k:0; if(it&&SEP(it)){it=0;k=-1;}
  if(k!=m->sel){m->sel=k;mdmg();} if(L==0){ if(it&&it->sub){ if(menu_open<2||mn[1].it!=(const MI*)it->sub)open_sub(k); } else if(menu_open==2){mdmg();menu_open=1;} } return; } }
static void menu_click(void){ for(int L=menu_open-1;L>=0;L--){ Mn*m=&mn[L]; int k=mhit(m,mx,my); if(k==-2)continue; if(k<0||SEP(m->it+k))return; const MI*it=m->it+k;
  if(it->sub){open_sub(k);return;} int a=it->act; menu_close(); menu_act(a); return; } menu_close(); }
static void menu_key(int code){ Mn*m=&mn[menu_open-1]; int n=0; for(const MI*i=m->it;i->t;i++)n++;
  if(code==1){menu_close();return;}
  if(code==103||code==108){ int d=code==108?1:-1,k=m->sel<0?(d>0?-1:0):m->sel; for(int t=0;t<n;t++){k=(k+d+n)%n; if(!SEP(m->it+k))break;} m->sel=k; mdmg(); return; }
  if((code==106||code==28)&&m->sel>=0){ const MI*it=m->it+m->sel; if(it->sub){ if(menu_open==1){open_sub(m->sel);mn[1].sel=0;mdmg();} } else if(code==28){int a=it->act;menu_close();menu_act(a);} return; }
  if(code==105&&menu_open==2){mdmg();menu_open=1;} }
static int drag,dwin,dox,doy,rzm,rzx,rzy,rzw,rzh,rmx,rmy;
// tamanho minimo por app (calculadora tem layout fixo e nao redimensiona)
static void minsz(Win*w,int*mw,int*mh){ int t=w->type; *mw=160; *mh=TH+60;
  if(t==T_APPEAR){*mw=600;*mh=TH+456;} else if(t==T_NOTES){*mw=320;*mh=TH+160;} else if(t==T_FILES){*mw=480;*mh=TH+300;} else if(t==T_TERM){*mw=240;*mh=TH+100;} else if(t==T_TASKS){*mw=480;*mh=TH+300;} if(*mw>W)*mw=W; if(*mh>H-PH)*mh=H-PH; }
// ao soltar a janela na borda: topo=maximiza, esquerda/direita=metade da tela (restaura com duplo clique no titulo ou botao maximizar)
static void wsnap(int i){ Win*w=&ws[i]; if(!w->used||w->max||w->type==T_CALC)return; int z=my<=2?0:mx<=2?1:mx>=W-3?2:-1; if(z<0)return;
  int mw,mh; minsz(w,&mw,&mh); if(z&&W/2<mw)return; wdamage(i); w->sx=w->x;w->sy=w->y;w->sw=w->w;w->sh=w->h; w->y=0;w->h=H-PH;
  if(z==0){w->x=0;w->w=W;} else {w->w=W/2;w->x=z==1?0:W-W/2;} w->max=1; wdamage(i); damage(0,H-PH,W,PH); }
// redimensionar: bits 1=esq 2=dir 4=topo 8=base (bordas de 4px, cantos de 14px)
static int rzhit(Win*w){ if(w->max||w->min||w->type==T_CALC)return 0; int l=mx-w->x,r=w->x+w->w-1-mx,t=my-w->y,b=w->y+w->h-1-my,m=0; if(l<0||r<0||t<0||b<0)return 0;
  int eh=(t<3||b<4),ev=(l<4||r<4);
  if(l<4||(l<14&&eh))m|=1; if(r<4||(r<14&&eh))m|=2; if(t<3||(t<14&&ev))m|=4; if(b<4||(b<14&&ev))m|=8; if(r<14&&b<14)m|=10; return m; }
static int cur_pick(void){ static const char mp[11]={CU_ARROW,CU_W,CU_E,0,CU_N,CU_NW,CU_NE,0,CU_S,CU_SW,CU_SE}; int m=0;
  if(drag==2)m=rzm; else if(!drag&&!menu_open&&my<H-PH){ int k=pick(mx,my); if(k>=0)m=rzhit(&ws[k]); } return m<11?mp[m]:0; }
static const MI m_barra[]={{"Gerenciador de Tarefas",IC_TASKS,A_TASKS,0},{0}}; // botao direito na barra de tarefas
static void mouse_btn(int left,int right){
  if(mconf.on){ if(left)modo_clique(); return; }
  if(left){
    if(sl_open){ if(sl_hit()){ drag=4; sl_drag(); return; } sl_open=0; damage(SLX,SLY,34,138); if(my>=H-PH&&mx>=W-134&&mx<W-106)return; }
    if(menu_open){menu_click();return;}
    if(my>=H-PH){ int x=164; if(mx<68){ open_menu(0,-1); return; } if(mx>=W-104&&mx<W-80){ wifi_menu(); return; } if(mx>=W-134&&mx<W-106){ sl_open=1; vol_read(); damage(SLX,SLY,34,138); return; }
      if(mx>=70&&mx<158){ int k=(mx-70)/22; add_win(k==0?T_TERM:k==1?T_FILES:k==2?T_NOTES:T_CALC); damage(0,H-PH,W,PH); return; }
      for(int i=0;i<MAXW;i++)if(ws[i].used){ if(mx>=x&&mx<x+pb_w()){ Win*w=&ws[i]; if(w->min){w->min=0;set_focus(i);wdamage(i);} else if(i==focus){w->min=1;wdamage(i);focus_top();} else set_focus(i); damage(0,H-PH,W,PH); return;}  x+=pb_w()+4; } return; }
    int i=pick(mx,my);
    if(i<0){ int k=-1; for(int q=0;q<ND;q++)if(DOK(q)&&mx>=DIX(q)&&mx<DIX(q)+64&&my>=DIY(q)&&my<DIY(q)+52)k=q;
      if(dsel>=0&&dsel!=k)ddmg(dsel); if(k>=0){ long t=ms(); dsel=k; ddmg(k); if(k==dk&&t-dt<500){dk=-1;drag=0;dopen(k);damage(0,H-PH,W,PH);return;} dk=k;dt=t; drag=3;dwin=k;dox=mx-dpx[k];doy=my-dpy[k];dmv=0; } else dsel=-1; set_focus(-1); return; }
    if(dsel>=0){ddmg(dsel);dsel=-1;} set_focus(i); Win*w=&ws[i]; damage(0,H-PH,W,PH);
    { int m=rzhit(w); if(m){ drag=2;dwin=i;rzm=m;rzx=w->x;rzy=w->y;rzw=w->w;rzh=w->h;rmx=mx;rmy=my; return; } }
    if(my<w->y+TH){ int k=(w->x+w->w-mx-1)/20; if(mx>=w->x+w->w-61){ if(k==0)close_win(i); else if(k==1)toggle_max(i); else {w->min=1;wdamage(i);focus_top();} damage(0,H-PH,W,PH); return; }
      { long t=ms(); if(tw==i&&t-tl<400){tl=0;toggle_max(i);damage(0,H-PH,W,PH);return;} tw=i;tl=t; } if(!w->max){drag=1;dwin=i;dox=mx-w->x;doy=my-w->y;} }
    else app_click(i);
  }
  if(right&&!menu_open&&my>=H-PH){ if(sl_open){ sl_open=0; damage(SLX,SLY,34,138); } open_menu_w(m_barra,mx,-1); return; }
  if(right&&!menu_open&&my<H-PH){ int k=pick(mx,my); if(k<0)open_menu(mx,my); else if(my<ws[k].y+TH){ set_focus(k); mwin=k; open_menu_w(m_win,mx,my); }
    else if(ws[k].type==T_FILES){ Win*w=&ws[k]; Fm*f=&fm[w->ti]; int i=fm_hit(f,mx-(w->x+2),my-(w->y+TH),w->w-4,w->h-TH-2); if(i>-2){ set_focus(k); mwin=k; f->sel=i; wdamage(k); damage(0,H-PH,W,PH); ac_prep(f); open_menu_w(m_file,mx,my); } } }
}
static void mouse_move(int dx,int dy){ mx+=dx;my+=dy;if(mx<0)mx=0;if(my<0)my=0;if(mx>=W)mx=W-1;if(my>=H)my=H-1;
  if(drag==4){ sl_drag(); return; }
  if(drag==3){ int k=dwin,nx=mx-dox,ny=my-doy; if(nx<16)nx=16; if(ny<0)ny=0; if(nx>W-48)nx=W-48; if(ny>H-PH-52)ny=H-PH-52;
    if(nx!=dpx[k]||ny!=dpy[k]){ ddmg(k); dpx[k]=nx;dpy[k]=ny; ddmg(k); dk=-1; dmv=1; } menu_hover(); return; }
  if(drag&&ws[dwin].used){ Win*w=&ws[dwin]; if(drag==1&&dck!=dwin)dcap(dwin); wdamage(dwin); if(drag==1){w->x=mx-dox;w->y=my-doy;if(w->y<0)w->y=0;if(w->y>H-PH-TH)w->y=H-PH-TH;} else { int ddx=mx-rmx,ddy=my-rmy,nx=rzx,ny=rzy,nw=rzw,nh=rzh;
      int mw,mh; minsz(w,&mw,&mh);
      if(rzm&2)nw=rzw+ddx; if(rzm&1)nw=rzw-ddx; if(nw<mw)nw=mw; if(rzm&1){ nx=rzx+rzw-nw; if(nx<0){nx=0;nw=rzx+rzw;} } else if(nx+nw>W)nw=W-nx; if(nw<mw)nw=mw;
      if(rzm&8)nh=rzh+ddy; if(rzm&4)nh=rzh-ddy; if(nh<mh)nh=mh; if(rzm&4){ ny=rzy+rzh-nh; if(ny<0){ny=0;nh=rzy+rzh;} } else if(ny+nh>H-PH)nh=H-PH-ny; if(nh<mh)nh=mh;
      w->x=nx;w->y=ny;w->w=nw;w->h=nh; } wdamage(dwin); }
  ccur=cur_pick(); menu_hover(); }
static int hkey,hnext;
static long ms(void){ long t[2]; S2(265,0,t); return t[0]*1000+t[1]/1000000; }
static void key_act(int code){
  if(sn.on){senha_key(code);return;}
  if(alt&&code==59){ if(menu_open)menu_close(); else open_menu(0,-1); return; } if(menu_open){menu_key(code);return;}
  if(alt&&ctrl&&code==14){quit_req=1;return;} if(alt&&ctrl&&code==20){add_win(T_TERM);return;} if(alt&&ctrl&&code==83){add_win(T_TASKS);return;} if(alt&&ctrl&&code==37){abnt2=!abnt2;return;}
  if(alt&&code==62){ if(focus>=0)close_win(focus); damage(0,H-PH,W,PH); return; }
  if(alt&&code==15){ for(int k=0;k<nz;k++){int i=zo[k];if(!ws[i].min&&i!=focus){set_focus(i);damage(0,H-PH,W,PH);break;}} return; }
  if(focus>=0&&!alt){ int ty=ws[focus].type; if(ty==T_TERM)term_key(focus,code); else if(ty>=T_NOTES)app_key(focus,code); } }
static void key_ev(int code,int val){
  if(mconf.on&&val){ if(val==1&&(code==28||code==96))modo_fim(1); else if(val==1&&code==1)modo_fim(0); return; }
  if(!sn.on&&focus>=0&&ws[focus].used&&ws[focus].type==T_GBA){ int b=code==44?1:code==45?2:code==14?4:code==28?8:code==106?16:code==105?32:code==103?64:code==108?128:code==31?256:code==30?512:0;
    if(b){ if(val)gkeys|=b; else gkeys&=~b; gba_send(); return; }
    if(code==1&&val==1){ close_win(focus); damage(0,H-PH,W,PH); return; } }
  if(code==42||code==54)shift=val; else if(code==29||code==97)ctrl=val; else if(code==56)alt=val; else if(code==100)altgr=val;
  else if(code==58){ if(val)caps=!caps; }
  else if(val==1){ key_act(code); hkey=code; hnext=(int)ms()+rep_delay; if(code!=15&&code!=62&&code!=59)return; hkey=0; }
  if(val==0&&code==hkey)hkey=0; }

static int abp,abx,aby; // mouse absoluto (vmmouse do QEMU, evdev EV_ABS 0..65535): o ponteiro cai onde o do hospedeiro esta
static void abs_apply(void){ if(!abp)return; abp=0; int nx=(int)((long)abx*(W-1)/65535),ny=(int)((long)aby*(H-1)/65535); if(nx!=mx||ny!=my)mouse_move(nx-mx,ny-my); }
int cmain(void){
  kinit(); uid_=(int)S0(24); long fb0=S2(5,"/dev/fb0",2); if(fb0<0)return 1; vfd=fb0;
  u8 v[160],f[68]; if(S3(54,fb0,0x4600,v)<0||S3(54,fb0,0x4602,f)<0)return 2;
  W=*(int*)(v+0);H=*(int*)(v+4); int bpp=*(int*)(v+24); PITCH=*(int*)(f+44); if(bpp!=32)return 3;
  if(S3(54,fb0,0x46F0,font)<0)return 4;
  fon=S3(54,fb0,0x4621,0)>=0; fpg=0; px0=py0=0; px1=W; py1=H;   // 2 paginas se o kernel oferece (QEMU/Bochs)
  fb=(u32*)sc(192,0,PITCH*H*(fon?2:1),3,1,fb0,0); if((long)fb<0&&(long)fb>-4096)return 5;
  scn=(u32*)sc(192,0,W*H*4,3,0x22,-1,0); if((long)scn<0&&(long)scn>-4096)return 6;
  long ke=S2(5,"/dev/input/event0",0),me=S2(5,"/dev/input/event1",0);
  ilive=S3(500,2,0,0)==1;
  cfg_boot(); lastact=(int)ms(); mx=W/2;my=H/2; setwp(1); damage(0,0,W,H); focus=-1; render(); ox=mx;oy=my; abertura();
  int last=0;
  while(!quit_req){
    if(xreq){ const char*pt=xreq; xreq=0; long ft=S2(5,pt,0); if(ft>=0&&!xpid){ S1(6,ft);
      if(fon&&fpg){ S3(54,vfd,0x4621,0); fpg=0; }   // mostra a pagina 0, onde o jogo desenha
      S1(6,ke); S1(6,me); ke=me=-1;                  // as filas evdev sao do jogo enquanto ele roda
      { static char*ev0[]={0}; char*av[]={(char*)pt,0}; xpid=S0(2); if(xpid==0){ S3(11,pt,av,ev0); S1(1,127); } if(xpid<0)xpid=0; } } }
    if(xpid>0){ int st; long wr=S3(114,xpid,&st,1);
      if(wr==xpid||wr==-10){ xpid=0; ke=S2(5,"/dev/input/event0",0); me=S2(5,"/dev/input/event1",0); hkey=shift=ctrl=alt=altgr=drag=0; lastact=(int)ms(); px0=py0=0; px1=W; py1=H; damage(0,0,W,H); render(); ox=mx;oy=my; }
      else { long ts[2]={0,50000000}; S2(162,ts,0); continue; } }
    struct{int fd;short ev,rev;}p[3]={{(int)ke,1,0},{(int)me,1,0},{gsk,1,0}}; int to=istep==4||(gpid>0&&gsk<0)?0:hkey?20:paste_pid>0?60:250; // gsk>=0: dorme no poll e o gba acorda o rx a cada quadro (antes: poll sem espera + 4 ms de sleep)
    if(istep==4){ int s=istep,q=iprog; itick(); // redesenha so quando a porcentagem muda, e so a janela
      if(istep!=s||iprog!=q)for(int i=0;i<MAXW;i++)if(ws[i].used&&ws[i].type==T_INST&&!ws[i].min)wdamage(i); }
    S3(168,p,3,to); if(gpid>0&&gsk<0&&istep!=4&&!((p[0].rev|p[1].rev)&1)){ long ts[2]={0,4000000}; S2(162,ts,0); } int moved=0,dxs=0,dys=0;
    if((p[0].rev|p[1].rev)&1)lastact=(int)ms(); else if(idle_min&&!pwr&&(int)ms()-lastact>idle_min*60000){ pwr=3; damage(0,0,W,H); render(); lastact=(int)ms(); }
    if(pwr==3){ int any=0; for(int d=0;d<2;d++)if(p[d].rev&1){ u8 b[512]; S3(3,p[d].fd,b,sizeof b); any=1; } if(any){ pwr=0; damage(0,0,W,H); hkey=shift=ctrl=alt=altgr=drag=0; if(gpid>0){gkeys=0;gba_send();} } /* as solturas foram descartadas */ if(dx1>dx0){render();ox=mx;oy=my;} continue; } // suspenso: so acorda
    for(int d=0;d<2;d++)if(p[d].rev&1){ u8 b[16*32]; long n=S3(3,p[d].fd,b,sizeof b); for(long o=0;o+16<=n;o+=16){ unsigned short ty=*(unsigned short*)(b+o+8),cd=*(unsigned short*)(b+o+10); int val=*(int*)(b+o+12);
      if(d==0&&ty==1)key_ev(cd,val);
      else if(d==1){ if(ty==2){ if(cd==0)dxs+=val; else if(cd==1)dys+=val; else if(cd==8){ if(!vol_wheel(val))wheel(val); } moved=1; }
        else if(ty==3){ if(cd==0)abx=val; else if(cd==1)aby=val; abp=1; }
        else if(ty==1&&(cd==0x110||cd==0x111)){ int pri=mouse_left?0x111:0x110; abs_apply(); if(moved){mouse_move(dxs,dys);dxs=dys=0;moved=0;} if(val){mouse_btn(cd==pri,cd!=pri);} else if(cd==pri){ if(drag==3)snap(dwin); else if(drag==1)wsnap(dwin); drag=0; } } } } }
    abs_apply();
    if(moved){ int ax=dxs<0?-dxs:dxs,ay=dys<0?-dys:dys; if(mouse_accel){ if(ax>10)dxs*=2; if(ay>10)dys*=2; } { static int rxm,rym; rxm+=dxs*mvel; dxs=rxm/4; rxm-=dxs*4; rym+=dys*mvel; dys=rym/4; rym-=dys*4; } mouse_move(dxs,dys); }
    { static int mon_; if(mon_&&!mconf.on)cfg_save(); mon_=mconf.on; }
    if(mconf.on){ if(modo_venceu(&mconf,ms()))modo_fim(0); else damage(MDX,MDY,300,100); }
    abertura_reap();
    if(paste_pid>0){ int st; if(S3(114,paste_pid,&st,1)==paste_pid){ if(st&127)err_show("Copiar arquivos",st&127); fm_paste_done((st&127)?1:(st>>8)&255); } else fm_paste_tick(); }
    if(gpid>0){ int st;
      long wr=S3(114,gpid,&st,1); if(wr==gpid||wr==-10){ int sg=(wr==-10)?0:(st&127); const char*enm=(grom&&grom[0]&&grom[0]!='/')?"Demo 3D":"GBA"; gpid=0; gba_fin(); for(int i=0;i<MAXW;i++)if(ws[i].used&&ws[i].type==T_GBA){ if(grom&&grom[0]=='/'){ grom=0; wdamage(i); } else close_win(i); damage(0,H-PH,W,PH); } if(sg&&sg!=9)err_show(enm,sg); } /* ROM terminou/caiu: volta a tela preta; demo 3D fecha a janela */
      else if(gsk>=0){ if(p[2].rev&1){ u8 b[64]; while(S3(3,gsk,b,sizeof b)>0); } unsigned sq=gshm[0]; int l0,l1;
        if(sq!=gseq){ gseq=sq; if(quadro_muda(gbuf,(const u32*)gshm+4+(sq&1)*240*160,240,160,&l0,&l1))
          for(int i=0;i<MAXW;i++)if(ws[i].used&&ws[i].type==T_GBA&&!ws[i].min){ int d0,d1; quadro_faixa(l0,l1,160,ws[i].h-TH-2,&d0,&d1); damage(ws[i].x+2,ws[i].y+TH+d0,ws[i].w-4,d1-d0); } } }
      else { unsigned sq=0; S3(19,gfd,sizeof gnovo,0); int tem=S3(3,gfd,&sq,4)==4; int l0,l1; // so le o quadro se o contador mudou (f3ddemo nao tem contador)
        S3(19,gfd,0,0);
        if((!tem||sq!=gseq)&&(gseq=sq,1)&&S3(3,gfd,gnovo,sizeof gnovo)==sizeof gnovo&&quadro_muda(gbuf,gnovo,240,160,&l0,&l1))
          for(int i=0;i<MAXW;i++)if(ws[i].used&&ws[i].type==T_GBA&&!ws[i].min){ int d0,d1; quadro_faixa(l0,l1,160,ws[i].h-TH-2,&d0,&d1); damage(ws[i].x+2,ws[i].y+TH+d0,ws[i].w-4,d1-d0); } } }
    if(hkey&&!mconf.on&&(int)ms()>=hnext){ key_act(hkey); hnext=(int)ms()+rep_rate; }
    { int b=(ms()/500)&1?0:1; if(b!=bl){bl=b; if(focus>=0&&ws[focus].type==T_TERM&&!ws[focus].min)wdamage(focus);} }
    if(rz_on&&rz_ok&&!drag&&!mconf.on&&!pwr&&gpid<=0&&(int)ms()>=rz_t){ rz_t=(int)ms()+250; u32 r[2]={0,0}; if(S3(54,vfd,0x46F4,r)<0)rz_ok=0; else if(r[0]&&r[1]&&(r[0]!=(u32)W||r[1]!=(u32)H)){ if(r[0]==rz_w&&r[1]==rz_h){ mode_set(r[0],r[1]); rz_w=rz_h=0; } else { rz_w=r[0]; rz_h=r[1]; } } else rz_w=rz_h=0; }
    u32 t=now(); if((int)t!=last){ last=(int)t; modo_externo(); if(!(t&1)&&wf_read())damage(W-110,H-PH,36,PH); damage(W-90,H-PH,90,PH); for(int i=0;i<MAXW;i++)if(ws[i].used&&ws[i].type==T_TASKS&&!ws[i].min){ tasks_refresh(ws[i].ti); wdamage(i); } for(int i=0;i<MAXW;i++)if(ws[i].used&&ws[i].type==T_CLOCK&&!ws[i].min)wdamage(i); }
    if(dck>=0&&(drag!=1||dwin!=dck))dend();
    if(mx!=ox||my!=oy){damage(ox-CS,oy-CS,2*CS,2*CS);damage(mx-CS,my-CS,2*CS,2*CS);} if(dx1>dx0){render();ox=mx;oy=my;}
  }
  if(gpid>0)gba_stop(); S1(6,fb0); return 0; }
__asm__(".globl _start\n_start:\n xor %ebp,%ebp\n call cmain\n mov %eax,%ebx\n mov $1,%eax\n int $0x80\n");
